//! Compiles programs with integers and strings straight from Ubi's IR to an object file, for development
//! builds. The first thing it cannot compile stops it, and the caller uses Rust instead.
//!
//! A string is a pointer that the runtime counts references to. Every expression gives its
//! user a reference to keep or release, and calls take over the references passed to them.
//! Faults end the program, so they release nothing.
use std::collections::{HashMap, VecDeque};

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I32, I64, I8};
use cranelift_codegen::ir::{
    AbiParam, Block, BlockArg, FuncRef, InstBuilder, MemFlagsData, Signature, Type, Value,
};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::Context;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{default_libcall_names, DataDescription, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

use crate::analyzer::{FunctionKey, ValueType};
use crate::ir::{BlockIr, ExprIr, ExprKind as E, FunctionIr, Program, StatementKind as S};
use crate::lexer::Symbol;
use crate::Span;

/// The same limit as in generated Rust. This backend never targets phones.
const MAX_CALLS: i32 = 1000;
/// Faults are the number in their code, such as 1 for UBI-R0001. Zero means none.
const OVERFLOW: i64 = 1;
const ZERO: i64 = 2;
const LENGTH: i64 = 3;
const CALLS: i64 = 5;

/// Strings are the only values this wide.
const STRING: Type = I64;

/// What stopped this backend, and where.
pub(crate) struct Unsupported {
    pub(crate) reason: String,
    pub(crate) span: Option<Span>,
}

type Lowered<T> = Result<T, Unsupported>;

fn unsupported<T>(reason: impl Into<String>, span: &Span) -> Lowered<T> {
    Err(Unsupported {
        reason: reason.into(),
        span: Some(span.clone()),
    })
}

fn failed(error: impl std::fmt::Display) -> Unsupported {
    Unsupported {
        reason: error.to_string(),
        span: None,
    }
}

/// The result of running an expression.
#[derive(Clone, Copy)]
enum Out {
    Value(Value),
    Unit,
    /// It returned, faulted or left a loop. No code can follow it in this block.
    Never,
}

/// The machine type for a Ubi type, or none for unit.
fn machine_type(ty: ValueType, span: &Span) -> Lowered<Option<Type>> {
    match ty {
        ValueType::Int => Ok(Some(I32)),
        ValueType::Bool => Ok(Some(I8)),
        ValueType::String => Ok(Some(STRING)),
        ValueType::Unit => Ok(None),
        other => unsupported(format!("the type {}", other.name()), span),
    }
}

/// Exports `ubi_entry`, which runs `main` and stores its value where it is told to. It
/// returns 0 for int, 1 for bool, 2 for unit, 3 for a string and 10 more than a fault.
pub(crate) fn compile(program: &Program, entry: &str) -> Lowered<Vec<u8>> {
    let main = program
        .functions
        .get(&(entry.to_owned(), "main".to_owned()))
        .filter(|main| main.exported && main.parameters.is_empty())
        .ok_or_else(|| failed("it needs an exported main() without parameters"))?;

    let mut flags = settings::builder();
    let mut set = |name, value| flags.set(name, value).map_err(failed);
    set("is_pic", if cfg!(windows) { "false" } else { "true" })?;
    // Windows grows a stack one page at a time, so large frames must touch each page.
    set("enable_probestack", "true")?;
    set("probestack_strategy", "inline")?;
    set(
        "enable_verifier",
        if cfg!(debug_assertions) {
            "true"
        } else {
            "false"
        },
    )?;
    let isa = cranelift_native::builder()
        .map_err(failed)?
        .finish(settings::Flags::new(flags))
        .map_err(failed)?;
    let object = ObjectBuilder::new(isa, "ubi", default_libcall_names()).map_err(failed)?;

    let mut functions = Functions {
        module: ObjectModule::new(object),
        ids: HashMap::new(),
        queue: VecDeque::new(),
    };
    let mut context = Context::new();
    let mut scratch = FunctionBuilderContext::new();
    let main_id = functions.id(main)?;
    // Only functions that `main` can reach matter.
    while let Some(function) = functions.queue.pop_front() {
        let id = functions.id(function)?;
        functions.module.clear_context(&mut context);
        context.func.signature = signature(function)?;
        let config = functions.module.target_config();
        let mut builder = FunctionBuilder::new(&mut context.func, &mut scratch);
        lower_function(program, &mut functions, &mut builder, function)?;
        builder.finalize(config);
        functions
            .module
            .define_function(id, &mut context)
            .map_err(failed)?;
    }
    define_entry(
        &mut functions.module,
        &mut context,
        &mut scratch,
        main,
        main_id,
    )?;
    functions.module.finish().emit().map_err(failed)
}

/// Functions take their parameters and the call depth. They return their value, if any,
/// and a fault.
fn signature(function: &FunctionIr) -> Lowered<Signature> {
    if function.asynchronous {
        return unsupported("async functions", &function.span);
    }
    if function.generic {
        return unsupported("generic functions", &function.span);
    }
    let mut signature = Signature::new(CallConv::Fast);
    for parameter in &function.parameters {
        let Some(ty) = machine_type(parameter.ty, &parameter.span)? else {
            return unsupported("unit parameters", &parameter.span);
        };
        signature.params.push(AbiParam::new(ty));
    }
    signature.params.push(AbiParam::new(I32));
    if let Some(ty) = machine_type(function.return_type, &function.span)? {
        signature.returns.push(AbiParam::new(ty));
    }
    signature.returns.push(AbiParam::new(I32));
    Ok(signature)
}

fn define_entry(
    module: &mut ObjectModule,
    context: &mut Context,
    scratch: &mut FunctionBuilderContext,
    main: &FunctionIr,
    main_id: FuncId,
) -> Lowered<()> {
    module.clear_context(context);
    context.func.signature = module.make_signature();
    context.func.signature.params.push(AbiParam::new(I64));
    context.func.signature.returns.push(AbiParam::new(I32));
    let id = module
        .declare_function("ubi_entry", Linkage::Export, &context.func.signature)
        .map_err(failed)?;
    let config = module.target_config();
    let mut builder = FunctionBuilder::new(&mut context.func, scratch);
    let block = builder.create_block();
    builder.append_block_params_for_function_params(block);
    builder.switch_to_block(block);
    let output = builder.block_params(block)[0];
    let target = module.declare_func_in_func(main_id, builder.func);
    let depth = builder.ins().iconst(I32, 0);
    let call = builder.ins().call(target, &[depth]);
    let results = builder.inst_results(call).to_vec();
    let fault = *results.last().unwrap();
    let (kind, value) = match main.return_type {
        ValueType::Int => (0, builder.ins().uextend(I64, results[0])),
        ValueType::Bool => (1, builder.ins().uextend(I64, results[0])),
        ValueType::String => (3, results[0]),
        _ => (2, output),
    };
    builder
        .ins()
        .store(MemFlagsData::trusted(), value, output, 0);
    let kind = builder.ins().iconst(I32, kind);
    let ten = builder.ins().iconst(I32, 10);
    let code = builder.ins().iadd(fault, ten);
    let result = builder.ins().select(fault, code, kind);
    builder.ins().return_(&[result]);
    builder.seal_all_blocks();
    builder.finalize(config);
    module.define_function(id, context).map_err(failed)
}

/// Functions already declared, and those still to compile.
struct Functions<'a> {
    module: ObjectModule,
    ids: HashMap<&'a FunctionKey, FuncId>,
    queue: VecDeque<&'a FunctionIr>,
}

impl<'a> Functions<'a> {
    fn id(&mut self, function: &'a FunctionIr) -> Lowered<FuncId> {
        if let Some(id) = self.ids.get(&function.key) {
            return Ok(*id);
        }
        let name = format!("f{}", self.ids.len());
        let id = self
            .module
            .declare_function(&name, Linkage::Local, &signature(function)?)
            .map_err(failed)?;
        self.ids.insert(&function.key, id);
        self.queue.push_back(function);
        Ok(id)
    }

    /// A function of the runtime in native_runtime.rs.in.
    fn runtime(&mut self, name: &str, inputs: &[Type], output: Option<Type>) -> Lowered<FuncId> {
        let abi = |ty| {
            let parameter = AbiParam::new(ty);
            if ty == I8 {
                parameter.uext()
            } else {
                parameter
            }
        };
        let mut signature = self.module.make_signature();
        signature.params.extend(inputs.iter().copied().map(abi));
        signature.returns.extend(output.map(abi));
        self.module
            .declare_function(name, Linkage::Import, &signature)
            .map_err(failed)
    }
}

fn lower_function<'a>(
    program: &'a Program,
    functions: &mut Functions<'a>,
    builder: &mut FunctionBuilder,
    function: &'a FunctionIr,
) -> Lowered<()> {
    let start = builder.create_block();
    builder.append_block_params_for_function_params(start);
    builder.switch_to_block(start);
    builder.seal_block(start);
    let inputs = builder.block_params(start).to_vec();
    let fail = builder.create_block();
    let mut lowerer = Lowerer {
        program,
        functions,
        fail,
        depth: *inputs.last().unwrap(),
        returns: function.return_type,
        scopes: vec![HashMap::new()],
        owned: Vec::new(),
        loops: Vec::new(),
        targets: HashMap::new(),
        builder,
    };
    let limit = lowerer.compare(IntCC::UnsignedGreaterThanOrEqual, lowerer.depth, MAX_CALLS);
    lowerer.fault_if(limit, CALLS);
    for (parameter, value) in function.parameters.iter().zip(inputs) {
        lowerer.bind(&parameter.name, value);
    }
    let result = lowerer.block(&function.body)?;
    if !matches!(result, Out::Never) {
        lowerer.return_value(result, &function.span)?;
    }

    let fault = builder.append_block_param(fail, I32);
    builder.switch_to_block(fail);
    builder.seal_block(fail);
    builder.set_cold_block(fail);
    let mut results = Vec::new();
    if let Some(ty) = machine_type(function.return_type, &function.span)? {
        results.push(builder.ins().iconst(ty, 0));
    }
    results.push(fault);
    builder.ins().return_(&results);
    Ok(())
}

/// A string this function must release.
#[derive(Clone, Copy)]
enum Owned {
    Variable(Variable),
    /// An operand that waits for the ones after it.
    Value(Value),
}

struct Loop {
    next: Block,
    exit: Block,
    /// How many strings were owned outside the loop's body.
    owned: usize,
}

struct Lowerer<'a, 'f, 'b, 'c> {
    program: &'a Program,
    functions: &'f mut Functions<'a>,
    builder: &'f mut FunctionBuilder<'b>,
    /// Returns the fault it receives.
    fail: Block,
    depth: Value,
    returns: ValueType,
    scopes: Vec<HashMap<&'c str, Variable>>,
    owned: Vec<Owned>,
    /// Innermost last.
    loops: Vec<Loop>,
    targets: HashMap<FuncId, FuncRef>,
}

impl<'a: 'c, 'c> Lowerer<'a, '_, '_, 'c> {
    fn block(&mut self, block: &'a BlockIr) -> Lowered<Out> {
        let outside = self.owned.len();
        self.scopes.push(HashMap::new());
        let result = self.statements(block);
        self.scopes.pop();
        if !matches!(result, Err(_) | Ok(Out::Never)) {
            self.release_from(outside)?;
        }
        self.owned.truncate(outside);
        result
    }

    fn statements(&mut self, block: &'a BlockIr) -> Lowered<Out> {
        for statement in &block.statements {
            if let Out::Never = self.statement(&statement.kind, &statement.span)? {
                return Ok(Out::Never);
            }
        }
        match &block.tail {
            Some(tail) => self.expr(tail),
            None => Ok(Out::Unit),
        }
    }

    fn statement(&mut self, statement: &'a S, span: &Span) -> Lowered<Out> {
        match statement {
            S::Let { name, value, .. } => match self.expr(value)? {
                Out::Value(value) => self.bind(name, value),
                Out::Unit => return unsupported("unit variables", span),
                Out::Never => return Ok(Out::Never),
            },
            S::Assign { name, value } => {
                let result = self.expr(value)?;
                let Some(value) = self.value(result, &value.span)? else {
                    return Ok(Out::Never);
                };
                let variable = self.variable(name, span)?;
                let old = self.builder.use_var(variable);
                self.release(old)?;
                self.builder.def_var(variable, value);
            }
            S::Expression(value) => match self.expr(value)? {
                Out::Value(value) => self.release(value)?,
                Out::Unit => {}
                Out::Never => return Ok(Out::Never),
            },
            S::Return(value) => {
                let result = match value {
                    Some(value) => self.expr(value)?,
                    None => Out::Unit,
                };
                if !matches!(result, Out::Never) {
                    self.return_value(result, span)?;
                }
                return Ok(Out::Never);
            }
            S::While { condition, body } => return self.while_loop(condition, body),
            S::For {
                name,
                iterable,
                body,
            } => return self.for_loop(name, iterable, body),
            S::Break | S::Continue => {
                let Some(&Loop { next, exit, owned }) = self.loops.last() else {
                    return unsupported("a loop exit here", span);
                };
                self.release_from(owned)?;
                let target = if matches!(statement, S::Break) {
                    exit
                } else {
                    next
                };
                self.builder.ins().jump(target, &[]);
                return Ok(Out::Never);
            }
            S::LetPattern { .. } => return unsupported("destructuring", span),
        }
        Ok(Out::Unit)
    }

    fn while_loop(&mut self, condition: &'a ExprIr, body: &'a BlockIr) -> Lowered<Out> {
        let test = self.builder.create_block();
        self.builder.ins().jump(test, &[]);
        self.builder.switch_to_block(test);
        // An exit in the condition belongs to the loop outside.
        let result = self.expr(condition)?;
        let Some(condition) = self.value(result, &condition.span)? else {
            self.builder.seal_block(test);
            return Ok(Out::Never);
        };
        let (inside, exit) = (self.builder.create_block(), self.builder.create_block());
        self.builder.ins().brif(condition, inside, &[], exit, &[]);
        self.enter(inside);
        self.loop_body(body, test, exit)?;
        self.builder.seal_block(test);
        self.enter(exit);
        Ok(Out::Unit)
    }

    fn for_loop(&mut self, name: &'a str, iterable: &'a ExprIr, body: &'a BlockIr) -> Lowered<Out> {
        if iterable.ty == ValueType::String {
            return self.for_character(name, iterable, body);
        }
        let bounds = match &iterable.kind {
            E::Builtin { name, arguments } if name == "range" => arguments.as_slice(),
            _ => {
                return unsupported(
                    "loops over anything except a range or string",
                    &iterable.span,
                )
            }
        };
        let Some(bounds) = self.operands(bounds)? else {
            return Ok(Out::Never);
        };
        let [start, end] = bounds[..] else {
            return unsupported("this range", &iterable.span);
        };
        let counter = self.builder.declare_var(I32);
        self.builder.def_var(counter, start);
        let [test, inside, next, exit] = [(); 4].map(|()| self.builder.create_block());
        self.builder.ins().jump(test, &[]);

        self.builder.switch_to_block(test);
        let item = self.builder.use_var(counter);
        let more = self.builder.ins().icmp(IntCC::SignedLessThan, item, end);
        self.builder.ins().brif(more, inside, &[], exit, &[]);

        self.enter(inside);
        self.scopes.push(HashMap::new());
        self.bind(name, item);
        let result = self.loop_body(body, next, exit);
        self.scopes.pop();
        result?;

        // The item is below the end, so this cannot overflow.
        self.enter(next);
        let one = self.builder.ins().iconst(I32, 1);
        let following = self.builder.ins().iadd(item, one);
        self.builder.def_var(counter, following);
        self.builder.ins().jump(test, &[]);
        self.builder.seal_block(test);
        self.enter(exit);
        Ok(Out::Unit)
    }

    /// Runs the body with one string for each Unicode scalar.
    fn for_character(
        &mut self,
        name: &'a str,
        iterable: &'a ExprIr,
        body: &'a BlockIr,
    ) -> Lowered<Out> {
        let result = self.expr(iterable)?;
        let Some(text) = self.value(result, &iterable.span)? else {
            return Ok(Out::Never);
        };
        let outside = self.owned.len();
        self.owned.push(Owned::Value(text));
        let position = self.builder.declare_var(I64);
        let zero = self.builder.ins().iconst(I64, 0);
        self.builder.def_var(position, zero);
        let [next, inside, exit] = [(); 3].map(|()| self.builder.create_block());
        self.builder.ins().jump(next, &[]);

        // The position after this scalar, or zero at the end.
        self.builder.switch_to_block(next);
        let start = self.builder.use_var(position);
        let end = self.runtime("ubi_next", &[text, start], Some(I64))?;
        self.builder.def_var(position, end);
        self.builder.ins().brif(end, inside, &[], exit, &[]);

        self.enter(inside);
        let item = self.runtime("ubi_part", &[text, start, end], Some(STRING))?;
        self.scopes.push(HashMap::new());
        self.loops.push(Loop {
            next,
            exit,
            owned: self.owned.len(),
        });
        self.bind(name, item);
        let result = self.block(body);
        self.loops.pop();
        self.scopes.pop();
        if !matches!(result?, Out::Never) {
            // The item is owned by the body, unlike the string it came from.
            self.release_from(outside + 1)?;
            self.builder.ins().jump(next, &[]);
        }
        self.builder.seal_block(next);
        self.enter(exit);
        self.owned.truncate(outside + 1);
        self.release_from(outside)?;
        self.owned.truncate(outside);
        Ok(Out::Unit)
    }

    fn loop_body(&mut self, body: &'a BlockIr, next: Block, exit: Block) -> Lowered<()> {
        self.loops.push(Loop {
            next,
            exit,
            owned: self.owned.len(),
        });
        let result = self.block(body);
        self.loops.pop();
        if !matches!(result?, Out::Never) {
            self.builder.ins().jump(next, &[]);
        }
        Ok(())
    }

    fn expr(&mut self, expr: &'a ExprIr) -> Lowered<Out> {
        Ok(Out::Value(match &expr.kind {
            E::Integer(n) => self.integer(*n),
            E::Bool(b) => self.builder.ins().iconst(I8, i64::from(*b)),
            E::Unit => return Ok(Out::Unit),
            E::Local(name) => {
                let variable = self.variable(name, &expr.span)?;
                let value = self.builder.use_var(variable);
                if expr.ty == ValueType::String {
                    self.runtime("ubi_retain", &[value], None)?;
                }
                value
            }
            E::String(text) => self.literal(text)?,
            E::Block(block) => return self.block(block),
            E::If {
                condition,
                then_branch,
                else_branch,
            } => return self.if_else(expr, condition, then_branch, else_branch),
            E::Call { target, arguments } => return self.call(expr, target, arguments),
            E::Unary { operator, operand } => {
                let result = self.expr(operand)?;
                let Some(value) = self.value(result, &operand.span)? else {
                    return Ok(Out::Never);
                };
                match (operator, expr.ty) {
                    (Symbol::Minus, ValueType::Int) => {
                        let smallest = self.compare(IntCC::Equal, value, i32::MIN);
                        self.fault_if(smallest, OVERFLOW);
                        self.builder.ins().ineg(value)
                    }
                    (Symbol::Bang, ValueType::Bool) => {
                        let one = self.builder.ins().iconst(I8, 1);
                        self.builder.ins().bxor(value, one)
                    }
                    _ => return unsupported("this operator", &expr.span),
                }
            }
            E::Binary {
                left,
                operator,
                right,
            } => return self.binary(expr, left, *operator, right),
            E::Builtin { name, arguments } => return self.builtin(expr, name, arguments),
            E::Match { .. } => return unsupported("`match`", &expr.span),
            // Mostly values of other types, so the type says the most.
            _ => {
                machine_type(expr.ty, &expr.span)?;
                return unsupported("this expression", &expr.span);
            }
        }))
    }

    fn if_else(
        &mut self,
        expr: &ExprIr,
        condition: &'a ExprIr,
        then_branch: &'a BlockIr,
        else_branch: &'a ExprIr,
    ) -> Lowered<Out> {
        let result = self.expr(condition)?;
        let Some(condition) = self.value(result, &condition.span)? else {
            return Ok(Out::Never);
        };
        let [yes, no, after] = [(); 3].map(|()| self.builder.create_block());
        self.builder.ins().brif(condition, yes, &[], no, &[]);
        self.enter(yes);
        let first = self.block(then_branch)?;
        let first = self.join(first, after, expr)?;
        self.enter(no);
        let second = self.expr(else_branch)?;
        let second = self.join(second, after, expr)?;
        if !first && !second {
            return Ok(Out::Never);
        }
        self.after(after, expr)
    }

    /// Ends a branch of `expr`. Returns whether the branch continues after it.
    fn join(&mut self, result: Out, after: Block, expr: &ExprIr) -> Lowered<bool> {
        if matches!(result, Out::Never) {
            return Ok(false);
        }
        match (result, machine_type(expr.ty, &expr.span)?) {
            (Out::Value(value), Some(_)) => {
                self.builder.ins().jump(after, &[BlockArg::Value(value)])
            }
            (Out::Unit, None) => self.builder.ins().jump(after, &[]),
            _ => return unsupported("branches with different types", &expr.span),
        };
        Ok(true)
    }

    fn after(&mut self, after: Block, expr: &ExprIr) -> Lowered<Out> {
        self.enter(after);
        Ok(match machine_type(expr.ty, &expr.span)? {
            Some(ty) => Out::Value(self.builder.append_block_param(after, ty)),
            None => Out::Unit,
        })
    }

    fn call(
        &mut self,
        expr: &ExprIr,
        target: &'a FunctionKey,
        arguments: &'a [ExprIr],
    ) -> Lowered<Out> {
        let Some(mut arguments) = self.operands(arguments)? else {
            return Ok(Out::Never);
        };
        let Some(function) = self.program.functions.get(target) else {
            return unsupported("this call", &expr.span);
        };
        let id = self.functions.id(function)?;
        let target = self.target(id);
        let one = self.builder.ins().iconst(I32, 1);
        arguments.push(self.builder.ins().iadd(self.depth, one));
        let call = self.builder.ins().call(target, &arguments);
        let results = self.builder.inst_results(call).to_vec();
        let fault = *results.last().unwrap();
        let next = self.builder.create_block();
        self.builder
            .ins()
            .brif(fault, self.fail, &[BlockArg::Value(fault)], next, &[]);
        self.enter(next);
        Ok(match results[..] {
            [value, _] => Out::Value(value),
            _ => Out::Unit,
        })
    }

    fn binary(
        &mut self,
        expr: &ExprIr,
        left: &'a ExprIr,
        operator: Symbol,
        right: &'a ExprIr,
    ) -> Lowered<Out> {
        use Symbol::*;
        if matches!(operator, AndAnd | OrOr) {
            let result = self.expr(left)?;
            let Some(a) = self.value(result, &left.span)? else {
                return Ok(Out::Never);
            };
            let [rest, after] = [(); 2].map(|()| self.builder.create_block());
            let known = [BlockArg::Value(a)];
            if operator == AndAnd {
                self.builder.ins().brif(a, rest, &[], after, &known);
            } else {
                self.builder.ins().brif(a, after, &known, rest, &[]);
            }
            self.enter(rest);
            let result = self.expr(right)?;
            self.join(result, after, expr)?;
            return self.after(after, expr);
        }
        let Some(values) = self.operands([left, right])? else {
            return Ok(Out::Never);
        };
        let (a, b) = (values[0], values[1]);
        if left.ty == ValueType::String {
            return Ok(Out::Value(match operator {
                Plus => self.runtime("ubi_concat", &values, Some(STRING))?,
                EqualEqual => self.runtime("ubi_equal", &values, Some(I8))?,
                BangEqual => {
                    let equal = self.runtime("ubi_equal", &values, Some(I8))?;
                    let one = self.builder.ins().iconst(I8, 1);
                    self.builder.ins().bxor(equal, one)
                }
                _ => return unsupported("this operator", &expr.span),
            }));
        }
        if expr.ty == ValueType::Int {
            return self.arithmetic(expr, a, operator, b, right);
        }
        // Booleans have no order, so signed comparisons only ever see integers.
        let condition = match operator {
            EqualEqual => IntCC::Equal,
            BangEqual => IntCC::NotEqual,
            Less => IntCC::SignedLessThan,
            LessEqual => IntCC::SignedLessThanOrEqual,
            Greater => IntCC::SignedGreaterThan,
            GreaterEqual => IntCC::SignedGreaterThanOrEqual,
            _ => return unsupported("this operator", &expr.span),
        };
        Ok(Out::Value(self.builder.ins().icmp(condition, a, b)))
    }

    fn arithmetic(
        &mut self,
        expr: &ExprIr,
        a: Value,
        operator: Symbol,
        b: Value,
        right: &ExprIr,
    ) -> Lowered<Out> {
        use Symbol::*;
        if matches!(operator, Slash | Percent) {
            let divisor = match right.kind {
                E::Integer(n) => Some(n),
                _ => None,
            };
            if divisor.is_none_or(|n| n == 0) {
                let zero = self.compare(IntCC::Equal, b, 0);
                self.fault_if(zero, ZERO);
            }
            if operator == Percent {
                // The smallest integer % -1 is 0 here, as in Ubi.
                return Ok(Out::Value(self.builder.ins().srem(a, b)));
            }
            if divisor.is_none_or(|n| n == -1) {
                let smallest = self.compare(IntCC::Equal, a, i32::MIN);
                let negative = self.compare(IntCC::Equal, b, -1);
                let overflow = self.builder.ins().band(smallest, negative);
                self.fault_if(overflow, OVERFLOW);
            }
            return Ok(Out::Value(self.builder.ins().sdiv(a, b)));
        }
        let (value, overflow) = match operator {
            Plus => self.builder.ins().sadd_overflow(a, b),
            Minus => self.builder.ins().ssub_overflow(a, b),
            Star => self.builder.ins().smul_overflow(a, b),
            _ => return unsupported("this operator", &expr.span),
        };
        self.fault_if(overflow, OVERFLOW);
        Ok(Out::Value(value))
    }

    /// Built-in functions that the runtime has too. It takes over their arguments.
    fn builtin(&mut self, expr: &ExprIr, name: &str, arguments: &'a [ExprIr]) -> Lowered<Out> {
        use ValueType::{Bool, Int, String};
        let types: Vec<_> = arguments.iter().map(|argument| argument.ty).collect();
        let function = match (name, &types[..]) {
            ("length", [String]) => "ubi_length",
            ("toString", [Int]) => "ubi_int_text",
            ("toString", [Bool]) => "ubi_bool_text",
            ("toString", [String]) => return self.expr(&arguments[0]),
            ("contains", [String, String]) => "ubi_contains",
            ("startsWith", _) => "ubi_starts_with",
            ("endsWith", _) => "ubi_ends_with",
            ("indexOf", _) => "ubi_index_of",
            ("lastIndexOf", _) => "ubi_last_index_of",
            ("trim", _) => "ubi_trim",
            ("asciiLower", _) => "ubi_ascii_lower",
            ("asciiUpper", _) => "ubi_ascii_upper",
            ("reverseString", _) => "ubi_reverse",
            ("replace", _) => "ubi_replace",
            ("slice", _) => "ubi_slice",
            _ => return unsupported(format!("`{name}`"), &expr.span),
        };
        let Some(values) = self.operands(arguments)? else {
            return Ok(Out::Never);
        };
        let result = self.runtime(function, &values, machine_type(expr.ty, &expr.span)?)?;
        if name == "length" {
            let long = self.compare(IntCC::SignedLessThan, result, 0);
            self.fault_if(long, LENGTH);
        }
        Ok(Out::Value(result))
    }

    /// Calls a runtime function, which must have exactly these types. The result is
    /// meaningless when it returns nothing.
    fn runtime(&mut self, name: &str, inputs: &[Value], output: Option<Type>) -> Lowered<Value> {
        let types: Vec<_> = inputs
            .iter()
            .map(|value| self.builder.func.dfg.value_type(*value))
            .collect();
        let id = self.functions.runtime(name, &types, output)?;
        let target = self.target(id);
        let call = self.builder.ins().call(target, inputs);
        Ok(self
            .builder
            .inst_results(call)
            .first()
            .copied()
            .unwrap_or(self.depth))
    }

    fn target(&mut self, id: FuncId) -> FuncRef {
        *self.targets.entry(id).or_insert_with(|| {
            self.functions
                .module
                .declare_func_in_func(id, self.builder.func)
        })
    }

    fn literal(&mut self, text: &str) -> Lowered<Value> {
        let module = &mut self.functions.module;
        let id = module
            .declare_anonymous_data(false, false)
            .map_err(failed)?;
        let mut data = DataDescription::new();
        // An empty section would have no address.
        data.define(if text.is_empty() { " " } else { text }.as_bytes().into());
        module.define_data(id, &data).map_err(failed)?;
        let place = module.declare_data_in_func(id, self.builder.func);
        let start = self.builder.ins().symbol_value(I64, place);
        let length = self.builder.ins().iconst(I64, text.len() as i64);
        self.runtime("ubi_text", &[start, length], Some(STRING))
    }

    fn release(&mut self, value: Value) -> Lowered<()> {
        if self.builder.func.dfg.value_type(value) == STRING {
            self.runtime("ubi_release", &[value], None)?;
        }
        Ok(())
    }

    /// Releases every string owned since there were `outside` of them. The list stays,
    /// because other paths through the code still own them.
    fn release_from(&mut self, outside: usize) -> Lowered<()> {
        for index in (outside..self.owned.len()).rev() {
            let value = match self.owned[index] {
                Owned::Variable(variable) => self.builder.use_var(variable),
                Owned::Value(value) => value,
            };
            self.release(value)?;
        }
        Ok(())
    }

    /// Runs operands in order, or returns none if one of them never completes.
    /// The caller then owns the values.
    fn operands(
        &mut self,
        operands: impl IntoIterator<Item = &'a ExprIr>,
    ) -> Lowered<Option<Vec<Value>>> {
        let outside = self.owned.len();
        let mut values = Vec::new();
        for operand in operands {
            let result = self.expr(operand)?;
            let Some(value) = self.value(result, &operand.span)? else {
                self.owned.truncate(outside);
                return Ok(None);
            };
            values.push(value);
            if operand.ty == ValueType::String {
                self.owned.push(Owned::Value(value));
            }
        }
        self.owned.truncate(outside);
        Ok(Some(values))
    }

    fn value(&self, result: Out, span: &Span) -> Lowered<Option<Value>> {
        match result {
            Out::Value(value) => Ok(Some(value)),
            Out::Never => Ok(None),
            Out::Unit => unsupported("unit values", span),
        }
    }

    fn return_value(&mut self, result: Out, span: &Span) -> Lowered<()> {
        let mut results = match (result, self.returns) {
            (Out::Value(value), ty) if ty != ValueType::Unit => vec![value],
            (Out::Unit, ValueType::Unit) => vec![],
            _ => return unsupported("this return value", span),
        };
        self.release_from(0)?;
        results.push(self.builder.ins().iconst(I32, 0));
        self.builder.ins().return_(&results);
        Ok(())
    }

    /// Cranelift wants the bits of a constant without its sign.
    fn integer(&mut self, n: i32) -> Value {
        self.builder.ins().iconst(I32, i64::from(n as u32))
    }

    fn compare(&mut self, condition: IntCC, value: Value, constant: i32) -> Value {
        let constant = self.integer(constant);
        self.builder.ins().icmp(condition, value, constant)
    }

    fn fault_if(&mut self, condition: Value, fault: i64) {
        let next = self.builder.create_block();
        let fault = [BlockArg::Value(self.builder.ins().iconst(I32, fault))];
        self.builder
            .ins()
            .brif(condition, self.fail, &fault, next, &[]);
        self.enter(next);
    }

    /// Continues in a block that no later code jumps to. Sealing it now keeps variables
    /// from passing through every block, which is slow in long functions.
    fn enter(&mut self, block: Block) {
        self.builder.switch_to_block(block);
        self.builder.seal_block(block);
    }

    fn bind(&mut self, name: &'c str, value: Value) {
        let ty = self.builder.func.dfg.value_type(value);
        let variable = self.builder.declare_var(ty);
        self.builder.def_var(variable, value);
        if ty == STRING {
            self.owned.push(Owned::Variable(variable));
        }
        self.scopes.last_mut().unwrap().insert(name, variable);
    }

    fn variable(&self, name: &str, span: &Span) -> Lowered<Variable> {
        match self.scopes.iter().rev().find_map(|scope| scope.get(name)) {
            Some(variable) => Ok(*variable),
            None => unsupported("this variable", span),
        }
    }
}

use std::collections::{BTreeMap, BTreeSet};

use crate::analyzer::{contains_function, FunctionKey, TypeInfo, ValueType};
use crate::diagnostics::Diagnostic;
use crate::ir::{BlockIr, ExprIr, ExprKind, FunctionIr, ModuleIr, Program, StatementKind};
use crate::lexer::Symbol;
use crate::span::Span;

pub(crate) fn emit(program: &Program) -> Result<BTreeMap<String, String>, Diagnostic> {
    let mut files = BTreeMap::new();
    if uses_host(program) {
        if program.modules.contains_key(".ubi-host.ubi") {
            return Err(Diagnostic::error(
                "UBI0011",
                "Source name reserved for generated host support",
                Span {
                    source_id: ".ubi-host.ubi".to_owned(),
                    start: 0,
                    end: 0,
                },
            ));
        }
        files.insert(
            ".ubi-host.mjs".to_owned(),
            include_str!("host_runtime.js").to_owned(),
        );
    }
    for (module_id, module) in &program.modules {
        let names = ModuleNames::new(module_id, module, program)?;
        files.insert(
            js_file_id(module_id),
            emit_module(module_id, module, &names, program)?,
        );
    }
    Ok(files)
}

fn uses_host(program: &Program) -> bool {
    program.functions.values().any(|function| {
        function
            .parameters
            .iter()
            .any(|parameter| matches!(parameter.ty, ValueType::Capability(_)))
    })
}

fn emit_module(
    module_id: &str,
    module: &ModuleIr,
    names: &ModuleNames,
    program: &Program,
) -> Result<String, Diagnostic> {
    let mut output = String::new();
    if uses_host(program) {
        output.push_str(&format!("import {{ isCapability as $ubi_is_capability, callHost as $ubi_call_host, callHostAsync as $ubi_call_host_async }} from {};\n", js_string(&relative_specifier(module_id, ".ubi-host.ubi"))));
    }
    for (local_name, target) in &module.imports {
        let binding = names
            .imports
            .get(local_name)
            .ok_or_else(|| invariant(module_id, 0))?;
        let specifier = relative_specifier(module_id, &target.0);
        output.push_str(&format!(
            "import {{ $ubi_internal_{} as {} }} from {};\n",
            target.1,
            binding,
            js_string(&specifier)
        ));
    }
    if !module.imports.is_empty() {
        output.push('\n');
    }

    output.push_str(RUNTIME);
    output.push_str(FOUNDATION_RUNTIME);
    // Emit the code first, so the tables hold only the types it decodes.
    let mut used = BTreeSet::new();
    let mut code = String::new();
    for key in &module.functions {
        let function = program
            .functions
            .get(key)
            .ok_or_else(|| invariant(module_id, 0))?;
        code.push('\n');
        code.push_str(&FunctionEmitter::new(names, &mut used).emit(function)?);
    }

    for (key, binding) in &names.exports {
        let function = program
            .functions
            .get(key)
            .ok_or_else(|| invariant(module_id, 0))?;
        code.push('\n');
        code.push_str(&emit_export_wrapper(
            function,
            names
                .functions
                .get(key)
                .ok_or_else(|| invariant(module_id, 0))?,
            binding,
            program,
            &mut used,
        ));
    }
    if !names.exports.is_empty() {
        for (key, _) in &names.exports {
            let implementation = names
                .functions
                .get(key)
                .ok_or_else(|| invariant(module_id, 0))?;
            code.push_str(&format!(
                "\nexport {{ {implementation} as $ubi_internal_{} }};\n",
                key.1
            ));
        }
        code.push('\n');
        code.push_str("export { ");
        for (index, (key, binding)) in names.exports.iter().enumerate() {
            if index != 0 {
                code.push_str(", ");
            }
            code.push_str(binding);
            code.push_str(" as ");
            code.push_str(&key.1);
        }
        code.push_str(" };\n");
    }
    output.push_str(&type_tables(program, used));
    output.push_str(&code);
    Ok(output)
}

/// Runtime tables for `roots` and every type they contain, keyed by type ID.
fn type_tables(program: &Program, roots: BTreeSet<ValueType>) -> String {
    let mut records = BTreeMap::new();
    let mut bounds = Vec::new();
    let mut types = BTreeMap::new();
    let mut pending: Vec<_> = roots.into_iter().collect();
    while let Some(ty) = pending.pop() {
        match ty {
            ValueType::Record(id) if !records.contains_key(&id) => {
                let record = &program.records[id];
                let mut fields = Vec::new();
                for (name, ty) in &record.fields {
                    fields.push(format!("[{}, {}]", js_string(name), type_descriptor(*ty)));
                    pending.push(*ty);
                }
                records.insert(id, format!("[{}]", fields.join(", ")));
                if let Some(limit) = record.bounds {
                    bounds.push(format!("{id}:[{},{}]", limit.min, limit.max));
                }
            }
            ValueType::List(id)
            | ValueType::Option(id)
            | ValueType::Tuple(id)
            | ValueType::Map(id)
            | ValueType::Enum(id)
                if !types.contains_key(&id) =>
            {
                let mut describe = |ty: ValueType| {
                    pending.push(ty);
                    type_descriptor(ty)
                };
                let descriptor = match &program.types[id] {
                    TypeInfo::List(inner) | TypeInfo::Option(inner) => describe(*inner),
                    TypeInfo::Tuple(elements) => {
                        let elements: Vec<_> = elements.iter().map(|ty| describe(*ty)).collect();
                        format!("[{}]", elements.join(", "))
                    }
                    TypeInfo::Map { key, value } => {
                        format!("[{}, {}]", describe(*key), describe(*value))
                    }
                    TypeInfo::Enum { variants, .. } => {
                        let variants: Vec<_> = variants
                            .iter()
                            .map(|(tag, payloads)| {
                                let payloads: Vec<_> =
                                    payloads.iter().map(|ty| describe(*ty)).collect();
                                format!("[{}, [{}]]", js_string(tag), payloads.join(", "))
                            })
                            .collect();
                        format!("[{}]", variants.join(", "))
                    }
                    // These IDs never appear under the kinds matched above.
                    TypeInfo::Function { .. } | TypeInfo::Parameter { .. } => continue,
                };
                types.insert(id, descriptor);
            }
            _ => {}
        }
    }
    let table = |entries: BTreeMap<usize, String>| {
        entries
            .iter()
            .map(|(id, entry)| format!("{id}: {entry}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "\nconst $ubi_record_types = {{{}}};\nconst $ubi_bounds = {{{}}};\nconst $ubi_types = {{{}}};\n",
        table(records),
        bounds.join(","),
        table(types)
    )
}

struct ModuleNames {
    functions: BTreeMap<FunctionKey, String>,
    imports: BTreeMap<String, String>,
    imported_targets: BTreeMap<FunctionKey, String>,
    exports: Vec<(FunctionKey, String)>,
}

impl ModuleNames {
    fn new(module_id: &str, module: &ModuleIr, program: &Program) -> Result<Self, Diagnostic> {
        let mut functions = BTreeMap::new();
        let mut exports = Vec::new();
        for (index, key) in module.functions.iter().enumerate() {
            let function = program
                .functions
                .get(key)
                .ok_or_else(|| invariant(module_id, 0))?;
            functions.insert(key.clone(), format!("$ubi_fn{index}"));
            if function.exported {
                let index = exports.len();
                exports.push((key.clone(), format!("$ubi_export{index}")));
            }
        }

        let mut imports = BTreeMap::new();
        let mut imported_targets = BTreeMap::new();
        for (index, (local_name, target)) in module.imports.iter().enumerate() {
            let binding = format!("$ubi_import{index}");
            imports.insert(local_name.clone(), binding.clone());
            imported_targets.insert(target.clone(), binding);
        }

        Ok(Self {
            functions,
            imports,
            imported_targets,
            exports,
        })
    }

    fn call_target(&self, target: &FunctionKey) -> Option<&str> {
        self.imported_targets
            .get(target)
            .or_else(|| self.functions.get(target))
            .map(String::as_str)
    }
}

struct FunctionEmitter<'a> {
    used: &'a mut BTreeSet<ValueType>,
    names: &'a ModuleNames,
    local_index: usize,
    scopes: Vec<BTreeMap<String, String>>,
    /// Mutable lists and maps, by JavaScript name. They can change in place.
    owned: BTreeSet<String>,
    awaits: usize,
}

impl<'a> FunctionEmitter<'a> {
    fn new(names: &'a ModuleNames, used: &'a mut BTreeSet<ValueType>) -> Self {
        Self {
            used,
            names,
            local_index: 0,
            scopes: Vec::new(),
            owned: BTreeSet::new(),
            awaits: 0,
        }
    }

    fn emit(&mut self, function: &FunctionIr) -> Result<String, Diagnostic> {
        let mut parameter_scope = BTreeMap::new();
        let mut parameters = Vec::new();
        for parameter in &function.parameters {
            let local = self.new_local();
            parameter_scope.insert(parameter.name.clone(), local.clone());
            parameters.push(local);
        }
        parameters.push("$ubi_budget".to_owned());
        self.scopes.push(parameter_scope);
        let body = self.block_contents(&function.body, 2);
        self.scopes.pop();
        let body = body?;

        let function_name = self
            .names
            .functions
            .get(&function.key)
            .ok_or_else(|| invariant_span(&function.span))?;
        let mut output = format!(
            "{}function {function_name}({}) {{\n  $ubi_enter($ubi_budget);\n  try {{\n",
            if function.asynchronous { "async " } else { "" },
            parameters.join(", ")
        );
        output.push_str(&body);
        output.push_str("\n  } catch ($ubi_error) {\n");
        output.push_str(
            "    if ($ubi_error && $ubi_error[$ubi_return] === true) return $ubi_error.value;\n",
        );
        output.push_str("    throw $ubi_error;\n");
        output.push_str("  } finally {\n    $ubi_leave($ubi_budget);\n  }\n}\n");
        Ok(output)
    }

    fn block_contents(&mut self, block: &BlockIr, indent: usize) -> Result<String, Diagnostic> {
        self.scopes.push(BTreeMap::new());
        let result = self.block_contents_in_scope(block, indent);
        self.scopes.pop();
        result
    }

    fn block_contents_in_scope(
        &mut self,
        block: &BlockIr,
        indent: usize,
    ) -> Result<String, Diagnostic> {
        let prefix = spaces(indent);
        let mut lines = Vec::new();
        for statement in &block.statements {
            match &statement.kind {
                StatementKind::Let {
                    name,
                    mutable,
                    value,
                } => {
                    let ty = value.ty;
                    let value = self.expression(value, indent)?;
                    let local = self.new_local();
                    let binding = if *mutable { "let" } else { "const" };
                    lines.push(format!("{prefix}{binding} {local} = {value};"));
                    if *mutable && matches!(ty, ValueType::List(_) | ValueType::Map(_)) {
                        self.owned.insert(local.clone());
                    }
                    self.scopes
                        .last_mut()
                        .ok_or_else(|| invariant_span(&statement.span))?
                        .insert(name.clone(), local);
                }
                StatementKind::LetPattern { pattern, value } => {
                    let value = self.expression(value, indent)?;
                    let subject = self.new_local();
                    lines.push(format!("{prefix}const {subject} = {value};"));
                    let mut bindings = BTreeMap::new();
                    let mut declarations = Vec::new();
                    let condition =
                        self.pattern(pattern, &subject, &mut bindings, &mut declarations)?;
                    if condition != "true" {
                        lines.push(format!(
                            "{prefix}if (!({condition})) throw new TypeError(\"Invalid irrefutable pattern\");"
                        ));
                    }
                    lines.extend(
                        declarations
                            .into_iter()
                            .map(|declaration| format!("{prefix}{declaration}")),
                    );
                    self.scopes
                        .last_mut()
                        .ok_or_else(|| invariant_span(&statement.span))?
                        .extend(bindings);
                }
                StatementKind::Assign { name, value } => {
                    let local = self
                        .scopes
                        .iter()
                        .rev()
                        .find_map(|scope| scope.get(name))
                        .cloned()
                        .ok_or_else(|| invariant_span(&statement.span))?;
                    let changed = if self.owned.contains(&local) {
                        self.change_in_place(name, &local, value, indent)?
                    } else {
                        None
                    };
                    let value = match changed {
                        Some(value) => value,
                        None => self.expression(value, indent)?,
                    };
                    lines.push(format!("{prefix}{local} = {value};"));
                }
                StatementKind::Return(value) => {
                    let value = value
                        .as_ref()
                        .map(|value| self.expression(value, indent))
                        .transpose()?
                        .unwrap_or_else(|| "undefined".to_owned());
                    lines.push(format!(
                        "{prefix}throw {{ [$ubi_return]: true, value: {value} }};"
                    ));
                }
                StatementKind::Expression(expression) => {
                    let expression = self.expression(expression, indent)?;
                    lines.push(format!("{prefix}void ({expression});"));
                }
                StatementKind::While { condition, body } => {
                    let condition = self.expression(condition, indent)?;
                    let body = self.block_expression(body, indent + 1)?;
                    lines.push(format!("{prefix}while ({condition}) {{\n{prefix}  try {{ void ({body}); }} catch ($ubi_control) {{\n{prefix}    if ($ubi_control === $ubi_break) break;\n{prefix}    if ($ubi_control !== $ubi_continue) throw $ubi_control;\n{prefix}  }}\n{prefix}}}"));
                }
                StatementKind::For {
                    name,
                    iterable,
                    body,
                } => {
                    let iterable = self.expression(iterable, indent)?;
                    let local = self.new_local();
                    self.scopes
                        .push(BTreeMap::from([(name.clone(), local.clone())]));
                    let body = self.block_expression(body, indent + 1);
                    self.scopes.pop();
                    let body = body?;
                    lines.push(format!("{prefix}for (const {local} of $ubi_iter({iterable})) {{\n{prefix}  try {{ void ({body}); }} catch ($ubi_control) {{\n{prefix}    if ($ubi_control === $ubi_break) break;\n{prefix}    if ($ubi_control !== $ubi_continue) throw $ubi_control;\n{prefix}  }}\n{prefix}}}"));
                }
                StatementKind::Break => lines.push(format!("{prefix}throw $ubi_break;")),
                StatementKind::Continue => lines.push(format!("{prefix}throw $ubi_continue;")),
            }
        }
        let tail = block
            .tail
            .as_ref()
            .map(|expression| self.expression(expression, indent))
            .transpose()?
            .unwrap_or_else(|| "undefined".to_owned());
        lines.push(format!("{prefix}return {tail};"));
        Ok(lines.join("\n"))
    }

    /// Code that lets `name = append(name, ...)` and the like change the collection
    /// that `name` alone holds.
    fn change_in_place(
        &mut self,
        name: &str,
        local: &str,
        value: &ExprIr,
        indent: usize,
    ) -> Result<Option<String>, Diagnostic> {
        let (helper, arguments) = match &value.kind {
            ExprKind::Builtin {
                name: op,
                arguments,
            } if (op == "append" || op == "mapSet")
                && matches!(&arguments[0].kind, ExprKind::Local(first) if first == name)
                && !arguments.iter().any(|argument| argument.may_assign(name)) =>
            {
                let helper = if op == "append" {
                    "$ubi_append"
                } else {
                    "$ubi_map_set"
                };
                (helper, arguments[1..].iter().collect())
            }
            _ => match value.set_in_place(name) {
                Some((index, item)) => ("$ubi_set", vec![index, item]),
                None => return Ok(None),
            },
        };
        let mut code = format!("{helper}({local}");
        for argument in arguments {
            code.push_str(", ");
            code.push_str(&self.expression(argument, indent)?);
        }
        code.push(')');
        Ok(Some(code))
    }

    /// Read a local as a value that others can keep.
    fn read(&self, name: &str) -> Option<String> {
        let local = self.scopes.iter().rev().find_map(|scope| scope.get(name))?;
        Some(if self.owned.contains(local) {
            format!("$ubi_share({local})")
        } else {
            local.clone()
        })
    }

    /// Read a collection that is only looked at, before anything can change it.
    fn peek(
        &mut self,
        object: &ExprIr,
        others: &[ExprIr],
        indent: usize,
    ) -> Result<String, Diagnostic> {
        if let ExprKind::Local(name) = &object.kind {
            if !others.iter().any(|other| other.may_assign(name)) {
                let local = self.scopes.iter().rev().find_map(|scope| scope.get(name));
                return local.cloned().ok_or_else(|| invariant_span(&object.span));
            }
        }
        self.expression(object, indent)
    }

    fn expression(&mut self, expression: &ExprIr, indent: usize) -> Result<String, Diagnostic> {
        let value = match &expression.kind {
            ExprKind::Await(operand) => {
                self.awaits += 1;
                if let ExprKind::Tuple(branches) | ExprKind::List(branches) = &operand.kind {
                    // Capture even synchronous argument faults so every branch is joined.
                    let calls = branches
                        .iter()
                        .map(|branch| {
                            self.expression(branch, indent)
                                .map(|call| format!("(async () => {call})()"))
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    let make = if matches!(operand.kind, ExprKind::List(_)) {
                        "$ubi_make_list"
                    } else {
                        "$ubi_make_tuple"
                    };
                    format!("(await $ubi_join([{}], {make}))", calls.join(", "))
                } else {
                    format!("(await {})", self.expression(operand, indent)?)
                }
            }
            ExprKind::Integer(value) => value.to_string(),
            ExprKind::Float(value) => value.to_string(),
            ExprKind::String(value) => js_string(value),
            ExprKind::Bool(value) => value.to_string(),
            ExprKind::Unit => "undefined".to_owned(),
            ExprKind::List(elements) => {
                let elements = elements
                    .iter()
                    .map(|element| self.expression(element, indent))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("$ubi_make_list([{}])", elements.join(", "))
            }
            ExprKind::Tuple(elements) if elements.is_empty() => "undefined".to_owned(),
            ExprKind::Tuple(elements) => {
                let elements = elements
                    .iter()
                    .map(|element| self.expression(element, indent))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("$ubi_make_tuple([{}])", elements.join(", "))
            }
            ExprKind::Some(value) => format!("$ubi_some({})", self.expression(value, indent)?),
            ExprKind::None => "$ubi_none".to_owned(),
            ExprKind::Index { object, index } => format!(
                "$ubi_index({}, {})",
                self.peek(object, std::slice::from_ref(&**index), indent)?,
                self.expression(index, indent)?
            ),
            ExprKind::Builtin { name, arguments } => {
                let looks = matches!(name.as_str(), "length" | "mapGet" | "mapHas");
                let values = arguments
                    .iter()
                    .enumerate()
                    .map(|(i, argument)| match i {
                        0 if looks => self.peek(argument, &arguments[1..], indent),
                        _ => self.expression(argument, indent),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                self.used.insert(expression.ty);
                format!(
                    "$ubi_builtin({}, [{}], $ubi_budget, {})",
                    js_string(name),
                    values.join(", "),
                    type_descriptor(expression.ty)
                )
            }
            ExprKind::FunctionRef(target) => self
                .names
                .call_target(target)
                .ok_or_else(|| invariant_span(&expression.span))?
                .to_owned(),
            ExprKind::Propagate(value) => {
                format!("$ubi_propagate({})", self.expression(value, indent)?)
            }
            ExprKind::Invoke { callee, arguments } => {
                let callee = self.expression(callee, indent)?;
                let mut values = arguments
                    .iter()
                    .map(|argument| self.expression(argument, indent))
                    .collect::<Result<Vec<_>, _>>()?;
                values.push("$ubi_budget".to_owned());
                format!("({callee})({})", values.join(", "))
            }
            ExprKind::Arrow {
                parameters,
                body,
                captures,
            } => {
                let mut capture_scope = BTreeMap::new();
                let mut captured_values = Vec::new();
                let mut captured_names = Vec::new();
                for name in captures {
                    captured_values.push(
                        self.read(name)
                            .ok_or_else(|| invariant_span(&expression.span))?,
                    );
                    let local = self.new_local();
                    capture_scope.insert(name.clone(), local.clone());
                    captured_names.push(local);
                }
                self.scopes.push(capture_scope);
                let mut parameter_scope = BTreeMap::new();
                let mut names = Vec::new();
                for parameter in parameters {
                    let local = self.new_local();
                    parameter_scope.insert(parameter.name.clone(), local.clone());
                    names.push(local);
                }
                names.push("$ubi_budget".to_owned());
                self.scopes.push(parameter_scope);
                let body = self.expression(body, indent + 1);
                self.scopes.pop();
                self.scopes.pop();
                let body = body?;
                format!("(({}) => function({}) {{ $ubi_enter($ubi_budget); try {{ return {body}; }} catch ($ubi_error) {{ if ($ubi_error && $ubi_error[$ubi_return] === true) return $ubi_error.value; throw $ubi_error; }} finally {{ $ubi_leave($ubi_budget); }} }})({})", captured_names.join(", "), names.join(", "), captured_values.join(", "))
            }
            ExprKind::Match { subject, arms } => {
                let awaits = self.awaits;
                let subject = self.expression(subject, indent)?;
                let subject_name = self.new_local();
                let mut body = format!("const {subject_name} = {subject};\n");
                for arm in arms {
                    let mut bindings = BTreeMap::new();
                    let mut declarations = Vec::new();
                    let condition = self.pattern(
                        &arm.pattern,
                        &subject_name,
                        &mut bindings,
                        &mut declarations,
                    )?;
                    self.scopes.push(bindings);
                    let guard = arm
                        .guard
                        .as_ref()
                        .map(|guard| self.expression(guard, indent + 1))
                        .transpose();
                    let value = self.expression(&arm.body, indent + 1);
                    self.scopes.pop();
                    let guard = guard?.unwrap_or_else(|| "true".to_owned());
                    let value = value?;
                    body.push_str(&format!(
                        "if ({condition}) {{ {} if ({guard}) return {value}; }}\n",
                        declarations.join(" ")
                    ));
                }
                body.push_str("throw new Error(\"Non-exhaustive Ubi match\");");
                self.iife(&body, self.awaits != awaits)
            }
            ExprKind::Local(name) => self
                .read(name)
                .ok_or_else(|| invariant_span(&expression.span))?,
            ExprKind::Record { base, fields } => {
                let base = base
                    .as_ref()
                    .map(|base| self.expression(base, indent))
                    .transpose()?;
                let fields = fields
                    .iter()
                    .map(|(name, value)| {
                        Ok(format!(
                            "[{}, {}]",
                            js_string(name),
                            self.expression(value, indent)?
                        ))
                    })
                    .collect::<Result<Vec<_>, Diagnostic>>()?
                    .join(", ");
                match base {
                    Some(base) => format!("$ubi_update_record({base}, [{fields}])"),
                    None => format!("$ubi_make_record([{fields}])"),
                }
            }
            ExprKind::Enum { tag, values } => {
                let values = values
                    .iter()
                    .map(|value| self.expression(value, indent))
                    .collect::<Result<Vec<_>, _>>()?
                    .join(", ");
                format!("$ubi_make_enum({}, [{values}])", js_string(tag))
            }
            ExprKind::Member { object, name } if matches!(object.ty, ValueType::Option(_)) => {
                format!(
                    "((v) => v.tag === \"None\" ? $ubi_none : $ubi_some(v.value[{}]))({})",
                    js_string(name),
                    self.expression(object, indent)?
                )
            }
            ExprKind::Member { object, name } => format!(
                "({})[{}]",
                self.expression(object, indent)?,
                js_string(name)
            ),
            ExprKind::Call { target, arguments } => {
                let target = self
                    .names
                    .call_target(target)
                    .ok_or_else(|| invariant_span(&expression.span))?;
                let mut values = arguments
                    .iter()
                    .map(|argument| self.expression(argument, indent))
                    .collect::<Result<Vec<_>, _>>()?;
                values.push("$ubi_budget".to_owned());
                format!("{target}({})", values.join(", "))
            }
            ExprKind::Unary { operator, operand } => {
                let operand = self.expression(operand, indent)?;
                match operator {
                    Symbol::Minus if expression.ty == ValueType::Int => {
                        format!("$ubi_neg({operand})")
                    }
                    Symbol::Minus => format!("(-{operand})"),
                    Symbol::Bang => format!("(!{operand})"),
                    _ => return Err(invariant_span(&expression.span)),
                }
            }
            ExprKind::Binary {
                left,
                operator,
                right,
            } => {
                let record_equality =
                    matches!(
                        left.ty,
                        ValueType::Record(_)
                            | ValueType::List(_)
                            | ValueType::Tuple(_)
                            | ValueType::Option(_)
                            | ValueType::Enum(_)
                            | ValueType::Map(_)
                            | ValueType::Parameter(_)
                    ) && matches!(operator, Symbol::EqualEqual | Symbol::BangEqual);
                let left = self.expression(left, indent)?;
                let right = self.expression(right, indent)?;
                if record_equality {
                    let prefix = if *operator == Symbol::BangEqual {
                        "!"
                    } else {
                        ""
                    };
                    format!("({prefix}$ubi_equal({left}, {right}))")
                } else if expression.ty == ValueType::String && *operator == Symbol::Plus {
                    format!("$ubi_string({left} + {right})")
                } else if expression.ty == ValueType::Int {
                    match operator {
                        Symbol::Plus => format!("$ubi_add({left}, {right})"),
                        Symbol::Minus => format!("$ubi_sub({left}, {right})"),
                        Symbol::Star => format!("$ubi_mul({left}, {right})"),
                        Symbol::Slash => format!("$ubi_div({left}, {right})"),
                        Symbol::Percent => format!("$ubi_rem({left}, {right})"),
                        _ => return Err(invariant_span(&expression.span)),
                    }
                } else {
                    let operator =
                        js_operator(*operator).ok_or_else(|| invariant_span(&expression.span))?;
                    format!("({left} {operator} {right})")
                }
            }
            ExprKind::Block(block) => self.block_expression(block, indent)?,
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition = self.expression(condition, indent)?;
                let then_branch = self.block_expression(then_branch, indent)?;
                let else_branch = self.expression(else_branch, indent)?;
                format!("({condition} ? {then_branch} : {else_branch})")
            }
        };

        Ok(format!("({value})"))
    }

    fn block_expression(&mut self, block: &BlockIr, indent: usize) -> Result<String, Diagnostic> {
        let awaits = self.awaits;
        let contents = self.block_contents(block, indent + 1)?;
        Ok(self.iife(
            &format!("\n{contents}\n{}", spaces(indent)),
            self.awaits != awaits,
        ))
    }

    fn iife(&self, contents: &str, asynchronous: bool) -> String {
        if asynchronous {
            format!("(await (async () => {{ {contents} }})())")
        } else {
            format!("(() => {{ {contents} }})()")
        }
    }

    fn new_local(&mut self) -> String {
        let local = format!("$ubi_v{}", self.local_index);
        self.local_index += 1;
        local
    }

    fn pattern(
        &mut self,
        pattern: &crate::parser::Pattern,
        value: &str,
        bindings: &mut BTreeMap<String, String>,
        declarations: &mut Vec<String>,
    ) -> Result<String, Diagnostic> {
        use crate::parser::PatternKind;
        Ok(match &pattern.kind {
            PatternKind::Wildcard => "true".to_owned(),
            PatternKind::Binding(name) => {
                let local = self.new_local();
                declarations.push(format!("const {local} = {value};"));
                bindings.insert(name.name.clone(), local);
                "true".to_owned()
            }
            PatternKind::Integer(text) => {
                let integer = text
                    .parse::<i32>()
                    .map_err(|_| invariant_span(&pattern.span))?;
                format!("{value} === {integer}")
            }
            PatternKind::String(text) => format!("{value} === {}", js_string(text)),
            PatternKind::Bool(boolean) => format!("{value} === {boolean}"),
            PatternKind::None => format!("{value}.tag === \"None\""),
            PatternKind::Some(inner) => {
                let condition =
                    self.pattern(inner, &format!("{value}.value"), bindings, declarations)?;
                format!("({value}.tag === \"Some\" && ({condition}))")
            }
            PatternKind::Variant { name, payloads, .. } => {
                let mut conditions = vec![format!("{value}.tag === {}", js_string(&name.name))];
                for (index, payload) in payloads.iter().enumerate() {
                    let condition = self.pattern(
                        payload,
                        &format!("{value}.values[{index}]"),
                        bindings,
                        declarations,
                    )?;
                    conditions.push(format!("({condition})"));
                }
                format!("({})", conditions.join(" && "))
            }
            PatternKind::Tuple(patterns) if patterns.is_empty() => {
                format!("{value} === undefined")
            }
            PatternKind::Tuple(patterns) => {
                let mut conditions = vec![
                    format!("Array.isArray({value})"),
                    format!("{value}.length === {}", patterns.len()),
                ];
                for (index, pattern) in patterns.iter().enumerate() {
                    let condition = self.pattern(
                        pattern,
                        &format!("{value}[{index}]"),
                        bindings,
                        declarations,
                    )?;
                    conditions.push(format!("({condition})"));
                }
                format!("({})", conditions.join(" && "))
            }
        })
    }
}

fn emit_export_wrapper(
    function: &FunctionIr,
    implementation: &str,
    binding: &str,
    program: &Program,
    used: &mut BTreeSet<ValueType>,
) -> String {
    let count = function.parameters.len();
    let argument_checks = function
        .parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| js_argument_check(parameter.ty, &format!("$ubi_args[{index}]")))
        .collect::<Vec<_>>()
        .join(" && ");
    let argument_checks = if argument_checks.is_empty() {
        "true"
    } else {
        &argument_checks
    };
    let mut output = format!(
        "{}function {binding}(...$ubi_args) {{\n",
        if function.asynchronous { "async " } else { "" }
    );
    output.push_str(&format!("  if ($ubi_args.length !== {count}) throw new TypeError(\"Invalid Ubi function arguments\");\n  const $ubi_budget = $ubi_new_budget();\n"));
    if function
        .parameters
        .iter()
        .any(|parameter| contains_function(parameter.ty, &program.records, &program.types))
        || contains_function(function.return_type, &program.records, &program.types)
    {
        output.push_str("  throw new TypeError(\"Function-containing Ubi signatures cannot be invoked by hosts\");\n");
    }
    if function.generic {
        output.push_str("  throw new TypeError(\"Generic Ubi functions require a concrete exported wrapper\");\n");
    }
    for (index, parameter) in function.parameters.iter().enumerate() {
        if matches!(
            parameter.ty,
            ValueType::Record(_)
                | ValueType::List(_)
                | ValueType::Tuple(_)
                | ValueType::Option(_)
                | ValueType::Enum(_)
                | ValueType::Map(_)
        ) {
            used.insert(parameter.ty);
            output.push_str(&format!(
                "  $ubi_args[{index}] = $ubi_read_aggregate($ubi_args[{index}], {});\n",
                type_descriptor(parameter.ty)
            ));
        } else if parameter.ty == ValueType::Int {
            output.push_str(&format!(
                "  if ($ubi_args[{index}] === 0) $ubi_args[{index}] = 0;\n"
            ));
        }
    }
    output.push_str(&format!(
        "  if (!({})) throw new TypeError(\"Invalid Ubi function arguments\");\n",
        argument_checks
    ));
    output.push_str(&format!(
        "  try {{ return {}{implementation}(...$ubi_args, $ubi_budget); }} catch ($ubi_error) {{ $ubi_overflow($ubi_error); throw $ubi_error; }}\n}}\n",
        if function.asynchronous { "await " } else { "" }
    ));
    output
}

fn js_argument_check(ty: crate::analyzer::ValueType, value: &str) -> String {
    use crate::analyzer::ValueType;
    match ty {
        ValueType::Int => format!(
            "typeof {value} === \"number\" && Number.isInteger({value}) && {value} >= -2147483648 && {value} <= 2147483647"
        ),
        ValueType::Float => format!("typeof {value} === \"number\""),
        ValueType::Bool => format!("typeof {value} === \"boolean\""),
        ValueType::String => format!("$ubi_is_scalar_string({value})"),
        ValueType::Unit => format!("{value} === undefined"),
        ValueType::Record(_) | ValueType::List(_) | ValueType::Tuple(_) | ValueType::Option(_) | ValueType::Enum(_) | ValueType::Map(_) => "true".to_owned(),
        ValueType::Capability(kind) => format!("$ubi_is_capability({value}, {})", js_string(kind.name())),
        ValueType::Parameter(_) => "true".to_owned(),
        ValueType::Never | ValueType::Error | ValueType::Function(_) | ValueType::Range => "false".to_owned(),
    }
}

fn type_descriptor(ty: ValueType) -> String {
    match ty {
        ValueType::Record(id) => format!("[\"record\", {id}]"),
        ValueType::List(id) => format!("[\"list\", {id}]"),
        ValueType::Tuple(id) => format!("[\"tuple\", {id}]"),
        ValueType::Option(id) => format!("[\"option\", {id}]"),
        ValueType::Enum(id) => format!("[\"enum\", {id}]"),
        ValueType::Map(id) => format!("[\"map\", {id}]"),
        ValueType::Function(_) => js_string("function"),
        ValueType::Range => js_string("range"),
        _ => js_string(ty.name()),
    }
}

fn js_operator(operator: Symbol) -> Option<&'static str> {
    Some(match operator {
        Symbol::Plus => "+",
        Symbol::Minus => "-",
        Symbol::Star => "*",
        Symbol::Slash => "/",
        Symbol::Percent => "%",
        Symbol::EqualEqual => "===",
        Symbol::BangEqual => "!==",
        Symbol::Less => "<",
        Symbol::LessEqual => "<=",
        Symbol::Greater => ">",
        Symbol::GreaterEqual => ">=",
        Symbol::AndAnd => "&&",
        Symbol::OrOr => "||",
        _ => return None,
    })
}

fn js_file_id(source_id: &str) -> String {
    format!(
        "{}.mjs",
        source_id.strip_suffix(".ubi").unwrap_or(source_id)
    )
}

fn relative_specifier(importer_id: &str, target_id: &str) -> String {
    let mut importer_dirs: Vec<_> = importer_id.split('/').collect();
    importer_dirs.pop();
    let mut target_parts: Vec<_> = target_id.split('/').collect();
    let file = target_parts.pop().unwrap_or(target_id);
    let target_file = format!("{}.mjs", file.strip_suffix(".ubi").unwrap_or(file));
    let common = importer_dirs
        .iter()
        .zip(&target_parts)
        .take_while(|(left, right)| left == right)
        .count();

    let mut parts = vec!["..".to_owned(); importer_dirs.len() - common];
    parts.extend(target_parts[common..].iter().map(|part| (*part).to_owned()));
    parts.push(target_file);
    let relative = parts
        .iter()
        .map(|part| percent_encode_path_segment(part))
        .collect::<Vec<_>>()
        .join("/");
    if relative.starts_with("../") {
        relative
    } else {
        format!("./{relative}")
    }
}

fn percent_encode_path_segment(segment: &str) -> String {
    let mut output = String::new();
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            output.push(byte as char);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

fn js_string(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\u{0008}' => output.push_str("\\b"),
            '\u{000c}' => output.push_str("\\f"),
            '\u{2028}' => output.push_str("\\u2028"),
            '\u{2029}' => output.push_str("\\u2029"),
            character if character < ' ' => {
                output.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => output.push(character),
        }
    }
    output.push('"');
    output
}

fn spaces(indent: usize) -> String {
    "  ".repeat(indent)
}

fn invariant(source_id: &str, offset: usize) -> Diagnostic {
    Diagnostic::error(
        "UBI0090",
        "Compiler invariant failed while generating JavaScript",
        Span {
            source_id: source_id.to_owned(),
            start: offset,
            end: offset,
        },
    )
}

fn invariant_span(span: &Span) -> Diagnostic {
    Diagnostic::error(
        "UBI0090",
        "Compiler invariant failed while generating JavaScript",
        span.clone(),
    )
}

const FOUNDATION_RUNTIME: &str = r#"
const $ubi_break = Symbol("ubi:break");
const $ubi_continue = Symbol("ubi:continue");
const $ubi_aggregate_depth = Symbol.for("ubi:aggregate-depth:v1");
const $ubi_map = Symbol.for("ubi:map:v1");
const $ubi_map_index = Symbol.for("ubi:map-index:v1");
function $ubi_depth(value) { return value !== null && typeof value === "object" ? value[$ubi_aggregate_depth] || 0 : 0; }
function $ubi_freeze(value, children) {
  const depth = 1 + children.reduce((max, child) => Math.max(max, child && typeof child === "object" ? child[$ubi_aggregate_depth] || 0 : 0), 0);
  if (depth > 32) $ubi_fault("UBI-R0005", "Data is nested too deeply (limit 32)");
  Object.defineProperty(value, $ubi_aggregate_depth, { value: depth });
  return Object.freeze(value);
}
function $ubi_in_bounds(id, value) {
  const [min, max] = $ubi_bounds[id];
  const n = typeof value === "string" ? Array.from(value).length : value;
  return min <= n && n <= max;
}
function $ubi_make_record(entries) {
  const value = Object.fromEntries(entries);
  return $ubi_freeze(value, Object.values(value));
}
function $ubi_update_record(base, entries) { return $ubi_make_record(Object.entries(base).concat(entries)); }
function $ubi_make_list(values) {
  if (values.length > 2147483647) $ubi_fault("UBI-R0003", "List length limit exceeded");
  return $ubi_freeze(values, values);
}
async function $ubi_join(calls, make) {
  const results = await Promise.allSettled(calls);
  return make(results.map(result => {
    if (result.status === "rejected") throw result.reason;
    return result.value;
  }));
}
function $ubi_make_tuple(values) {
  if (values.length > 2147483647) $ubi_fault("UBI-R0003", "Tuple length limit exceeded");
  return $ubi_freeze(values, values);
}
function $ubi_some(value) { return $ubi_freeze({ tag: "Some", value }, [value]); }
function $ubi_make_map(entries) {
  if (entries.length > 2147483647) $ubi_fault("UBI-R0003", "Map length limit exceeded");
  entries.forEach(Object.freeze);
  return $ubi_freeze($ubi_mark_map(entries), entries.flat());
}
// Only the variable being assigned can hold a collection that is not frozen yet, so
// it can change in place. Every other read freezes it with $ubi_share first.
function $ubi_share(value) { return Object.isFrozen(value) ? value : Object.freeze(value); }
function $ubi_own(value) {
  if (!Object.isFrozen(value)) return value;
  const copy = value.slice();
  Object.defineProperty(copy, $ubi_aggregate_depth, { value: value[$ubi_aggregate_depth], writable: true });
  return value[$ubi_map] === true ? $ubi_mark_map(copy) : copy;
}
function $ubi_item_depth(value) {
  const depth = 1 + $ubi_depth(value);
  if (depth > 32) $ubi_fault("UBI-R0005", "Data is nested too deeply (limit 32)");
  return depth;
}
function $ubi_push(items, item, depth, kind) {
  if (items.length >= 2147483647) $ubi_fault("UBI-R0003", kind + " length limit exceeded");
  if (depth > items[$ubi_aggregate_depth]) items[$ubi_aggregate_depth] = depth;
  items.push(item);
}
function $ubi_replace(items, at, item, before, depth, depthOf) {
  items[at] = item;
  if (depth > items[$ubi_aggregate_depth]) items[$ubi_aggregate_depth] = depth;
  else if (depth < before && before === items[$ubi_aggregate_depth]) items[$ubi_aggregate_depth] = items.reduce((max, each) => Math.max(max, 1 + depthOf(each)), 1);
}
function $ubi_append(list, item) {
  const depth = $ubi_item_depth(item), items = $ubi_own(list);
  $ubi_push(items, item, depth, "List");
  return items;
}
// For `list = set(list, index, item) ?? list`. The Option around it adds a level.
function $ubi_set(list, index, item) {
  if (index < 0 || index >= list.length) return list;
  const depth = $ubi_item_depth(item), items = $ubi_own(list);
  $ubi_replace(items, index, item, 1 + $ubi_depth(items[index]), depth, $ubi_depth);
  $ubi_item_depth(items);
  return items;
}
function $ubi_map_set(map, key, value) {
  const depth = $ubi_item_depth(value), at = $ubi_find(map, key), entries = $ubi_own(map), entry = Object.freeze([key, value]);
  if (at < 0) {
    $ubi_push(entries, entry, depth, "Map");
    entries[$ubi_map_index].positions?.set(key, entries.length - 1);
  } else {
    $ubi_replace(entries, at, entry, 1 + $ubi_depth(entries[at][1]), depth, ([, each]) => $ubi_depth(each));
  }
  return entries;
}
function $ubi_mark_map(entries) {
  Object.defineProperty(entries, $ubi_map, { value: true });
  return Object.defineProperty(entries, $ubi_map_index, { value: { scanned: false, positions: undefined } });
}
// The position of a key, or -1. An index pays off from the second search of a map that is not tiny.
function $ubi_find(map, key) {
  const index = map[$ubi_map_index];
  if (index.positions === undefined) {
    if (map.length <= 8 || !index.scanned) {
      index.scanned = map.length > 8;
      for (let i = 0; i < map.length; i += 1) if (map[i][0] === key) return i;
      return -1;
    }
    index.positions = new Map();
    for (let i = 0; i < map.length; i += 1) index.positions.set(map[i][0], i);
  }
  return index.positions.get(key) ?? -1;
}
const $ubi_none = $ubi_freeze({ tag: "None" }, []);
function $ubi_make_enum(tag, values) {
  Object.freeze(values);
  return $ubi_freeze({ tag, values }, values);
}
function $ubi_equal(left, right, cache = new WeakMap()) {
  if (left === null || typeof left !== "object") return left === right;
  if (right === null || typeof right !== "object") return false;
  let rightPairs = cache.get(left);
  if (rightPairs?.has(right)) return rightPairs.get(right);
  let equal;
  if (left[$ubi_map] === true || right[$ubi_map] === true) {
    equal = left[$ubi_map] === true && right[$ubi_map] === true && left.length === right.length && left.every(([key, value]) => {
      const at = $ubi_find(right, key);
      return at >= 0 && $ubi_equal(value, right[at][1], cache);
    });
  } else {
    const names = Object.keys(left);
    equal = names.length === Object.keys(right).length && names.every(name => Object.prototype.hasOwnProperty.call(right, name) && $ubi_equal(left[name], right[name], cache));
  }
  if (rightPairs === undefined) {
    rightPairs = new WeakMap();
    cache.set(left, rightPairs);
  }
  rightPairs.set(right, equal);
  return equal;
}
function $ubi_string(value) {
  if (Array.from(value).length > 2147483647) $ubi_fault("UBI-R0003", "String length limit exceeded");
  return value;
}
function $ubi_index(value, index) {
  const values = typeof value === "string" ? Array.from(value) : value;
  return index < 0 || index >= values.length ? $ubi_none : $ubi_some(values[index]);
}
function* $ubi_iter(value) {
  if (value && value.$ubi_range === true) {
    for (let i = value.start; i < value.end; i += 1) yield i;
  } else {
    yield* value;
  }
}
function $ubi_read_aggregate(text, type) {
  if (typeof text !== "string") throw new TypeError("Aggregate arguments must be serialized JSON");
  let data;
  try { data = JSON.parse(text); } catch (error) { $ubi_overflow(error); throw new TypeError("Invalid aggregate JSON"); }
  return $ubi_decode(data, type, 0);
}
function $ubi_decode(data, type, depth) {
  if (Array.isArray(type)) {
    if (depth >= 32 || data === null || typeof data !== "object") throw new TypeError("Invalid aggregate data or nesting");
    const [kind, id] = type;
    if (kind === "list") {
      if (!Array.isArray(data)) throw new TypeError("Invalid list data");
      return $ubi_make_list(data.map(value => $ubi_decode(value, $ubi_types[id], depth + 1)));
    }
    if (kind === "map") {
      if (!Array.isArray(data)) throw new TypeError("Invalid map data");
      const entries = [], keys = new Set();
      for (const entry of data) {
        if (!Array.isArray(entry) || entry.length !== 2) throw new TypeError("Invalid map entry");
        const key = $ubi_decode(entry[0], $ubi_types[id][0], depth + 1);
        if (keys.has(key)) throw new TypeError("Duplicate map key");
        keys.add(key);
        entries.push([key, $ubi_decode(entry[1], $ubi_types[id][1], depth + 1)]);
      }
      return $ubi_make_map(entries);
    }
    if (kind === "tuple") {
      const elements = $ubi_types[id];
      if (!Array.isArray(data) || !Array.isArray(elements) || data.length !== elements.length) throw new TypeError("Invalid tuple arity");
      return $ubi_make_tuple(elements.map((elementType, index) => $ubi_decode(data[index], elementType, depth + 1)));
    }
    if (Array.isArray(data)) throw new TypeError("Invalid aggregate data");
    if (kind === "option") {
      const names = Object.keys(data);
      if (data.tag === "None" && names.length === 1) return $ubi_none;
      if (data.tag !== "Some" || names.length !== 2 || !Object.prototype.hasOwnProperty.call(data, "value")) throw new TypeError("Invalid Option data");
      return $ubi_some($ubi_decode(data.value, $ubi_types[id], depth + 1));
    }
    if (kind === "enum") {
      if (Object.keys(data).length !== 2 || !Object.prototype.hasOwnProperty.call(data, "tag") || !Object.prototype.hasOwnProperty.call(data, "values") || typeof data.tag !== "string" || !Array.isArray(data.values)) throw new TypeError("Invalid enum data");
      const variant = $ubi_types[id].find(([tag]) => tag === data.tag);
      if (!variant || variant[1].length !== data.values.length) throw new TypeError("Invalid enum variant or payload count");
      return $ubi_make_enum(data.tag, variant[1].map((type, index) => $ubi_decode(data.values[index], type, depth + 1)));
    }
    const fields = $ubi_record_types[id];
    if (Object.keys(data).length !== fields.length) throw new TypeError("Invalid record fields");
    const record = $ubi_make_record(fields.map(([name, fieldType]) => {
      if (!Object.prototype.hasOwnProperty.call(data, name)) throw new TypeError("Missing record field");
      return [name, $ubi_decode(data[name], fieldType, depth + 1)];
    }));
    if ($ubi_bounds[id] && !$ubi_in_bounds(id, record.value)) throw new TypeError("Refinement out of bounds");
    return record;
  }
  if (type === "unit" && data === null) data = undefined;
  if (type === "float" && typeof data === "string") {
    const specials = { "NaN": NaN, "+Infinity": Infinity, "-Infinity": -Infinity, "+0": 0, "-0": -0 };
    if (Object.prototype.hasOwnProperty.call(specials, data)) data = specials[data];
  }
  const valid = type === "int" ? typeof data === "number" && Number.isInteger(data) && data >= -2147483648 && data <= 2147483647
    : type === "float" ? typeof data === "number"
    : type === "bool" ? typeof data === "boolean"
    : type === "string" ? $ubi_is_scalar_string(data)
    : type === "unit" && data === undefined;
  if (!valid) throw new TypeError("Invalid aggregate element type");
  return type === "int" && data === 0 ? 0 : data;
}
// Check every string and count every value in valid JSON text. JSON.parse accepts
// lone surrogates and drops repeated object keys.
function $ubi_json_fits(text) {
  let left = 100000, depth = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "]" || c === "}") { depth--; continue; }
    if (c === '"') {
      const start = i;
      let escaped = false;
      while (text[++i] !== '"') if (text[i] === "\\") { escaped = true; i++; }
      if (escaped && !$ubi_is_scalar_string(JSON.parse(text.slice(start, i + 1)))) return false;
      let next = i + 1;
      while (" \t\r\n".includes(text[next] ?? "-")) next++;
      if (text[next] === ":") continue;
    } else if (/[-\w]/.test(c)) {
      while (/[-+.\w]/.test(text[i + 1] ?? "")) i++;
    } else if (c !== "[" && c !== "{") continue;
    if (--left < 0 || depth > 64) return false;
    if (c === "[" || c === "{") depth++;
  }
  return true;
}
function $ubi_json(value, target, path = []) {
  const limit = 4194304, encoder = new TextEncoder();
  let remaining = 100000, bytes = limit;
  function check(v, depth) {
    if (--remaining < 0 || depth > 64) throw new RangeError();
    if (typeof v === "string") {
      if (v.length > bytes || (bytes -= encoder.encode(v).length) < 0 || !$ubi_is_scalar_string(v)) throw new RangeError();
    } else if (v !== null && typeof v === "object") {
      for (const key of Object.keys(v)) check(v[key], depth + 1);
    } else if (target !== undefined && typeof v === "number" && !Number.isFinite(v)) throw new RangeError();
  }
  try {
    if (target !== undefined) {
      if (value.length > limit || encoder.encode(value).length > limit) return $ubi_none;
      let data = JSON.parse(value);
      if (!$ubi_json_fits(value)) return $ubi_none;
      check(data,0);
      for (const key of path) {
        if (data === null || typeof data !== "object" ||
            (Array.isArray(data) && !/^(0|[1-9][0-9]*)$/.test(key)) ||
            !Object.prototype.hasOwnProperty.call(data, key)) return $ubi_none;
        data = data[key];
      }
      return $ubi_some($ubi_decode(data, target, 0));
    }
    check(value,0);
    const text = JSON.stringify(value, (_, v) => v === undefined ? null :
      typeof v !== "number" ? v : Object.is(v,-0) ? "-0" : Number.isFinite(v) ? v :
      Number.isNaN(v) ? "NaN" : v > 0 ? "+Infinity" : "-Infinity");
    return encoder.encode(text).length <= limit ? $ubi_some(text) : $ubi_none;
  } catch (error) { $ubi_overflow(error); return $ubi_none; }
}
function $ubi_leap(y) { return y % 4 === 0 && (y % 100 !== 0 || y % 400 === 0); }
function $ubi_builtin(name, args, budget, type) {
  const [a, b, c] = args;
  switch (name) {
    case "consoleLog": case "storageGet": case "storageSet": case "storageRemove":
      return $ubi_call_host(name, args, response => $ubi_read_aggregate(response, type), $ubi_make_enum);
    case "storageGetAsync": case "storageSetAsync": case "storageRemoveAsync": case "httpGet": case "httpRequest":
      return $ubi_call_host_async(name, args, response => $ubi_read_aggregate(response, type), $ubi_make_enum);
    case "mapEmpty": return $ubi_make_map([]);
    case "mapSet": return $ubi_share($ubi_map_set(a, b, c));
    case "mapGet": { const at = $ubi_find(a, b); return at < 0 ? $ubi_none : $ubi_some(a[at][1]); }
    case "mapHas": return $ubi_find(a, b) >= 0;
    case "mapRemove": return $ubi_make_map(a.filter(([key]) => key !== b).map(([key, value]) => [key, value]));
    case "mapKeys": return $ubi_make_list(a.map(([key]) => key));
    case "mapValues": return $ubi_make_list(a.map(([, value]) => value));
    case "length": return typeof a === "string" ? Array.from(a).length : a.length;
    case "append": return $ubi_share($ubi_append(a, b));
    case "set": {
      if (b < 0 || b >= a.length) return $ubi_none;
      const result = a.slice(); result[b] = c;
      return $ubi_some($ubi_make_list(result));
    }
    case "map": {
      const result = [];
      for (const value of a) { result.push(b(value, budget)); }
      return $ubi_make_list(result);
    }
    case "filter": {
      const result = [];
      for (const value of a) { if (b(value, budget)) result.push(value); }
      return $ubi_make_list(result);
    }
    case "sliceList": return $ubi_make_list(a.slice(Math.max(0,b),Math.max(0,c)));
    case "concatLists": return $ubi_make_list(a.concat(b));
    case "anyMatch": case "allMatch": case "countWhere": case "findIndex": {
      let count=0;
      for(let i=0;i<a.length;i++){
        const found=b(a[i],budget);
        if(name==="allMatch" && !found) return false;
        if(!found) continue;
        if(name==="anyMatch") return true;
        if(name==="findIndex") return i;
        count++;
      }
      return name==="countWhere" ? count : name==="findIndex" ? -1 : name==="allMatch";
    }
    case "find": {
      for (const value of a) { if (b(value, budget)) return $ubi_some(value); }
      return $ubi_none;
    }
    case "fold": {
      let result = b;
      for (const value of a) { result = c(result, value, budget); }
      return result;
    }
    case "range": return Object.freeze({ $ubi_range: true, start: a, end: b });
    case "contains": return a.includes(b);
    case "startsWith": return a.startsWith(b);
    case "endsWith": return a.endsWith(b);
    case "refine": return $ubi_in_bounds($ubi_types[type[1]][1], a) ? $ubi_some($ubi_make_record([["value", a]])) : $ubi_none;
    case "jsonEncode": return $ubi_json(a);
    case "jsonDecode": case "jsonDecodeAt": return $ubi_json(a, $ubi_types[type[1]], b);
    case "asciiLower": return a.replace(/[A-Z]/g, ch => ch.toLowerCase());
    case "asciiUpper": return a.replace(/[a-z]/g, ch => ch.toUpperCase());
    case "reverseString": return Array.from(a).reverse().join("");
    case "indexOf":
    case "lastIndexOf": {
      const i = name === "indexOf" ? a.indexOf(b) : a.lastIndexOf(b);
      return i < 0 ? -1 : Array.from(a.slice(0,i)).length;
    }
    case "reverseList": return $ubi_make_list(a.slice().reverse());
    case "sortedInts": return $ubi_make_list(a.slice().sort((x,y) => x-y));
    case "isLeapYear": return $ubi_leap(a);
    case "daysInMonth": return [0,31,$ubi_leap(a)?29:28,31,30,31,30,31,31,30,31,30,31][b] ?? 0;
    case "trim": return a.replace(/^[ \t\r\n]+|[ \t\r\n]+$/g, "");
    case "split": return $ubi_make_list(b === "" ? Array.from(a) : a.split(b));
    case "join": return $ubi_string(a.join(b));
    case "replace": return $ubi_string(b === "" ? c + Array.from(a).join(c) + (a === "" ? "" : c) : a.split(b).join(c));
    case "slice": return Array.from(a).slice(Math.max(0, b), Math.max(0, c)).join("");
    case "abs":
      if (type === "int" && a === -2147483648) $ubi_fault("UBI-R0001", "Integer overflow");
      return Math.abs(a);
    case "min": return Math.min(a, b);
    case "max": return Math.max(a, b);
    case "clamp":
      if (b > c) $ubi_fault("UBI-R0003", "Invalid clamp bounds");
      return Math.min(Math.max(a, b), c);
    case "floor": return Math.floor(a);
    case "ceil": return Math.ceil(a);
    case "round": {
      if (!Number.isFinite(a)) return a;
      const magnitude = Math.abs(a), whole = Math.floor(magnitude);
      const result = magnitude - whole >= 0.5 ? whole + 1 : whole;
      return a < 0 || Object.is(a, -0) ? -result : result;
    }
    case "sqrt": return Math.sqrt(a);
    case "sin": return Math.sin(a);
    case "cos": return Math.cos(a);
    case "tan": return Math.tan(a);
    case "log": return Math.log(a);
    case "exp": return Math.exp(a);
    case "pow": return Math.pow(a, b);
    case "toFloat": return a;
    case "toInt": {
      const value = Math.trunc(a);
      return Number.isFinite(value) && value >= -2147483648 && value <= 2147483647 ? $ubi_some(value === 0 ? 0 : value) : $ubi_none;
    }
    case "parseInt": {
      if (!/^[+-]?[0-9]+(?![\s\S])/.test(a)) return $ubi_none;
      const value = Number(a);
      return Number.isInteger(value) && value >= -2147483648 && value <= 2147483647 ? $ubi_some(value === 0 ? 0 : value) : $ubi_none;
    }
    case "parseFloat": {
      if (!/^[+-]?[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?(?![\s\S])/.test(a)) return $ubi_none;
      const value = Number(a);
      return Number.isFinite(value) ? $ubi_some(value) : $ubi_none;
    }
    case "toString": return String(a);
    default: throw new Error("Unknown Ubi built-in");
  }
}
"#;

const RUNTIME: &str = r#"const $ubi_return = Symbol("ubi:return");
function $ubi_propagate(value) {
  if (value.tag === "Err" || value.tag === "None") throw { [$ubi_return]: true, value };
  return value.tag === "Some" ? value.value : value.values[0];
}
function $ubi_fault(code, message) { throw Object.freeze({ code, message }); }
function $ubi_new_budget() { return { depth: 0 }; }
function $ubi_too_deep() { $ubi_fault("UBI-R0005", "Too many nested calls (limit 1000)"); }
// The engine can run out of stack first. Report it as the same fault. Little
// stack is left here, so compare text without a regular expression.
function $ubi_overflow(error) {
  if (error instanceof Error && (error.message.startsWith("Maximum call stack") || error.message.startsWith("too much recursion"))) $ubi_too_deep();
}
function $ubi_enter(budget) {
  if (budget.depth >= 1000) $ubi_too_deep();
  budget.depth += 1;
}
function $ubi_leave(budget) { budget.depth -= 1; }
// Numbers hold every sum and difference of two ints exactly. A product they would
// round is far outside the int range. `| 0` also turns -0 into 0.
function $ubi_i32(value) {
  const result = value | 0;
  if (result !== value) $ubi_fault("UBI-R0001", "Integer overflow");
  return result;
}
function $ubi_add(left, right) { return $ubi_i32(left + right); }
function $ubi_sub(left, right) { return $ubi_i32(left - right); }
function $ubi_mul(left, right) { return $ubi_i32(left * right); }
function $ubi_neg(value) {
  if (value === -2147483648) $ubi_fault("UBI-R0001", "Integer overflow");
  return value === 0 ? 0 : -value;
}
function $ubi_div(left, right) {
  if (right === 0) $ubi_fault("UBI-R0002", "Integer division or remainder by zero");
  if (left === -2147483648 && right === -1) $ubi_fault("UBI-R0001", "Integer overflow");
  const value = Math.trunc(left / right);
  return value === 0 ? 0 : value;
}
function $ubi_rem(left, right) {
  if (right === 0) $ubi_fault("UBI-R0002", "Integer division or remainder by zero");
  if (left === -2147483648 && right === -1) return 0;
  const value = left % right;
  return value === 0 ? 0 : value;
}
function $ubi_is_scalar_string(value) {
  if (typeof value !== "string") return false;
  for (let i = 0; i < value.length; i += 1) {
    const unit = value.charCodeAt(i);
    if (unit >= 0xD800 && unit <= 0xDBFF) {
      const next = value.charCodeAt(i + 1);
      if (!(next >= 0xDC00 && next <= 0xDFFF)) return false;
      i += 1;
    } else if (unit >= 0xDC00 && unit <= 0xDFFF) {
      return false;
    }
  }
  return true;
}
"#;

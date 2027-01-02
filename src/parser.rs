use crate::lexer::{lex, Comment, LexError, Symbol, Token, TokenKind};
use crate::source::{MAX_NESTING, MAX_SOURCE_BYTES, MAX_TOKENS};
use crate::span::Span;

mod refinement;
pub(crate) use refinement::Bounds;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParseError {
    pub(crate) code: String,
    pub(crate) message: String,
    pub(crate) primary: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Module {
    pub(crate) breaks: Vec<usize>,
    /// Starts of the `<` and `>` tokens that delimit types, in source order.
    pub(crate) type_brackets: Vec<usize>,
    /// Starts of the `-` and `!` tokens that negate, in source order.
    pub(crate) negations: Vec<usize>,
    pub(crate) imports: Vec<Import>,
    pub(crate) declarations: Vec<Declaration>,
    pub(crate) comments: Vec<Comment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Import {
    pub(crate) names: Vec<Identifier>,
    pub(crate) path: String,
    pub(crate) path_span: Span,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Declaration {
    Function(Box<Function>),
    Record(Record),
    Enum(Enum),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Enum {
    pub(crate) exported: bool,
    pub(crate) name: Identifier,
    pub(crate) type_parameters: Vec<TypeParameter>,
    pub(crate) variants: Vec<Variant>,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Variant {
    pub(crate) name: Identifier,
    pub(crate) payloads: Vec<Type>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) bounds: Option<Bounds>,
    pub(crate) interface: bool,
    pub(crate) exported: bool,
    pub(crate) name: Identifier,
    pub(crate) type_parameters: Vec<TypeParameter>,
    pub(crate) fields: Vec<Parameter>,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Function {
    pub(crate) defaults: Vec<Option<Expr>>,
    pub(crate) exported: bool,
    pub(crate) asynchronous: bool,
    pub(crate) name: Identifier,
    pub(crate) type_parameters: Vec<TypeParameter>,
    pub(crate) parameters: Vec<Parameter>,
    pub(crate) return_type: Option<Type>,
    pub(crate) effects: Vec<Identifier>,
    pub(crate) body: Block,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Parameter {
    pub(crate) name: Identifier,
    pub(crate) ty: Type,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Type {
    pub(crate) name: String,
    pub(crate) arguments: Vec<Type>,
    /// The name alone, without type arguments or grouping parentheses.
    pub(crate) name_span: Span,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identifier {
    pub(crate) name: String,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TypeParameter {
    pub(crate) name: String,
    pub(crate) span: Span,
    pub(crate) bound: Option<Identifier>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) statements: Vec<Statement>,
    pub(crate) tail: Option<Box<Expr>>,
    pub(crate) span: Span,
    nesting: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Statement {
    pub(crate) kind: StatementKind,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StatementKind {
    Let {
        name: Identifier,
        mutable: bool,
        annotation: Option<Type>,
        value: Expr,
    },
    LetPattern {
        pattern: Pattern,
        annotation: Option<Type>,
        value: Expr,
    },
    Assign {
        target: Expr,
        value: Expr,
    },
    Return(Option<Expr>),
    While {
        condition: Expr,
        body: Block,
    },
    For {
        name: Identifier,
        iterable: Expr,
        body: Block,
    },
    Break,
    Continue,
    Expression(Expr),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Expr {
    pub(crate) kind: ExprKind,
    pub(crate) span: Span,
    nesting: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExprKind {
    Await(Box<Expr>),
    Integer {
        value: String,
        literal_span: Span,
    },
    Float {
        value: String,
        literal_span: Span,
    },
    String(String),
    Bool(bool),
    Unit,
    List(Vec<Expr>),
    Tuple(Vec<Expr>),
    Arrow {
        parameters: Vec<Parameter>,
        body: Box<Expr>,
    },
    Match {
        subject: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    Name(Identifier),
    Record {
        name: Identifier,
        base: Option<Box<Expr>>,
        fields: Vec<(Identifier, Expr)>,
    },
    Unary {
        operator: Symbol,
        operand: Box<Expr>,
    },
    Binary {
        left: Box<Expr>,
        operator: Symbol,
        right: Box<Expr>,
    },
    Call {
        labels: Vec<Identifier>,
        callee: Box<Expr>,
        arguments: Vec<Expr>,
    },
    Member {
        object: Box<Expr>,
        name: Identifier,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
        /// The opening bracket, if it starts a new line.
        new_line: Option<Span>,
    },
    Propagate(Box<Expr>),
    Block(Block),
    If {
        condition: Box<Expr>,
        then_branch: Block,
        else_branch: Box<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MatchArm {
    pub(crate) pattern: Pattern,
    pub(crate) guard: Option<Expr>,
    pub(crate) body: Expr,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pattern {
    pub(crate) kind: PatternKind,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PatternKind {
    Wildcard,
    Binding(Identifier),
    Integer(String),
    String(String),
    Bool(bool),
    Tuple(Vec<Pattern>),
    Some(Box<Pattern>),
    None,
    Variant {
        qualifier: Identifier,
        name: Identifier,
        payloads: Vec<Pattern>,
        called: bool,
    },
}

pub(crate) fn parse(source_id: &str, source: &str) -> Result<Module, ParseError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(ParseError {
            code: "UBI0090".to_owned(),
            message: "Compiler resource limit exceeded".to_owned(),
            primary: Span {
                source_id: source_id.to_owned(),
                start: 0,
                end: 0,
            },
        });
    }

    let lexed = lex(source_id, source).map_err(from_lex_error)?;
    if lexed.tokens.len().saturating_sub(1) > MAX_TOKENS {
        let token = &lexed.tokens[MAX_TOKENS];
        return Err(resource_error(token.span.clone()));
    }

    Parser {
        source,
        breaks: vec![],
        type_brackets: vec![],
        negations: vec![],
        header: false,
        tokens: lexed.tokens,
        comments: lexed.comments,
        position: 0,
        depth: 0,
    }
    .parse_module()
}

fn from_lex_error(error: LexError) -> ParseError {
    ParseError {
        code: error.code,
        message: error.message,
        primary: error.primary,
    }
}

pub(crate) const LIST_AS_INDEX: &str = "This `[` continues the line above as an index. To start a list, write `return [` or end the line above with `;`";

fn list_as_index(bracket: &Span) -> ParseError {
    ParseError {
        code: "UBI0002".to_owned(),
        message: LIST_AS_INDEX.to_owned(),
        primary: bracket.clone(),
    }
}

struct Parser<'a> {
    source: &'a str,
    breaks: Vec<usize>,
    type_brackets: Vec<usize>,
    negations: Vec<usize>,
    header: bool,
    tokens: Vec<Token>,
    comments: Vec<Comment>,
    position: usize,
    depth: usize,
}

mod sugar;

const AWAIT_POWER: u8 = 14;
impl Parser<'_> {
    fn parse_module(mut self) -> Result<Module, ParseError> {
        let mut imports = Vec::new();
        while self.at_keyword("import") {
            imports.push(self.parse_import()?);
        }

        let mut declarations = Vec::new();
        while !self.at_eof() {
            declarations.push(self.parse_declaration()?);
        }

        Ok(Module {
            breaks: self.breaks,
            type_brackets: self.type_brackets,
            negations: self.negations,
            imports,
            declarations,
            comments: self.comments,
        })
    }

    fn parse_import(&mut self) -> Result<Import, ParseError> {
        let start = self.expect_keyword("import")?.span;
        self.expect_symbol(Symbol::LBrace)?;
        let mut names = Vec::new();
        if !self.at_symbol(Symbol::RBrace) {
            loop {
                names.push(self.parse_identifier()?);
                if self.eat_symbol(Symbol::Comma).is_none() {
                    break;
                }
                if self.at_symbol(Symbol::RBrace) {
                    break;
                }
            }
        }
        self.expect_symbol(Symbol::RBrace)?;
        self.expect_keyword("from")?;
        let (path, path_span) = match &self.current().kind {
            TokenKind::String(path) => {
                let path = path.clone();
                let span = self.current().span.clone();
                self.advance();
                (path, span)
            }
            _ => return Err(self.error("Expected an import path string")),
        };
        let end = self.statement_end()?;
        if names.is_empty() {
            return Err(ParseError {
                code: "UBI0002".to_owned(),
                message: "An import requires at least one name".to_owned(),
                primary: self.previous().span.clone(),
            });
        }
        Ok(Import {
            names,
            path,
            path_span,
            span: cover(&start, &end),
        })
    }

    fn parse_declaration(&mut self) -> Result<Declaration, ParseError> {
        let export_span = self.eat_keyword("export").map(|token| token.span);
        let exported = export_span.is_some();
        if self.at_keyword("fn") || self.at_keyword("async") {
            return self
                .parse_function(exported, export_span)
                .map(Box::new)
                .map(Declaration::Function);
        }
        let interface =
            matches!(&self.current().kind, TokenKind::Identifier(s) if s == "interface");
        let alias = self.word("type");
        if self.at_keyword("record") || interface || alias {
            let start = self.advance().span.clone();
            let name = self.parse_identifier()?;
            if alias && self.eat_symbol(Symbol::Equal).is_some() {
                let ty = self.parse_type()?;
                if !matches!(ty.name.as_str(), "int" | "string")
                    || !ty.arguments.is_empty()
                    || !self.word("where")
                {
                    return Err(self.error("Expected int or string followed by where and a range"));
                }
                self.advance();
                let predicate = self.parse_expression(0)?;
                let bounds = Bounds::parse(&predicate, ty.name == "string")?;
                let end = self.statement_end()?;
                let span = ty.span.clone();
                return Ok(Declaration::Record(Record {
                    bounds: Some(bounds),
                    interface: false,
                    exported,
                    name,
                    type_parameters: vec![],
                    fields: vec![Parameter {
                        name: Identifier {
                            name: "value".into(),
                            span: span.clone(),
                        },
                        ty,
                        span,
                    }],
                    span: cover(export_span.as_ref().unwrap_or(&start), &end),
                }));
            }
            let type_parameters = self.parse_generics()?;
            self.expect_symbol(Symbol::LBrace)?;
            let mut fields = Vec::new();
            while !self.at_symbol(Symbol::RBrace) {
                let name = self.parse_identifier()?;
                self.expect_symbol(Symbol::Colon)?;
                let ty = self.parse_type()?;
                if interface && ty.name != "fn" {
                    return Err(ParseError {
                        code: "UBI0020".into(),
                        message: "Interface members require a function type".into(),
                        primary: ty.span,
                    });
                }
                fields.push(Parameter {
                    span: cover(&name.span, &ty.span),
                    name,
                    ty,
                });
                if self.eat_symbol(Symbol::Comma).is_none() {
                    break;
                }
            }
            if interface && fields.is_empty() {
                return Err(self.error("An interface requires at least one function"));
            }
            let end = self.expect_symbol(Symbol::RBrace)?.span;
            return Ok(Declaration::Record(Record {
                bounds: None,
                interface,
                exported,
                name,
                type_parameters,
                fields,
                span: cover(export_span.as_ref().unwrap_or(&start), &end),
            }));
        }
        if self.at_keyword("enum") {
            let start = self.advance().span.clone();
            let name = self.parse_identifier()?;
            let type_parameters = self.parse_generics()?;
            self.expect_symbol(Symbol::LBrace)?;
            let mut variants = Vec::new();
            loop {
                let name = self.parse_identifier()?;
                let mut payloads = Vec::new();
                if self.eat_symbol(Symbol::LParen).is_some() {
                    loop {
                        payloads.push(self.parse_type()?);
                        if self.eat_symbol(Symbol::Comma).is_none()
                            || self.at_symbol(Symbol::RParen)
                        {
                            break;
                        }
                    }
                    self.expect_symbol(Symbol::RParen)?;
                }
                variants.push(Variant { name, payloads });
                if self.eat_symbol(Symbol::Comma).is_none() || self.at_symbol(Symbol::RBrace) {
                    break;
                }
            }
            let end = self.expect_symbol(Symbol::RBrace)?.span;
            return Ok(Declaration::Enum(Enum {
                exported,
                name,
                type_parameters,
                variants,
                span: cover(export_span.as_ref().unwrap_or(&start), &end),
            }));
        }
        if is_unsupported_keyword(self.current()) {
            return Err(self.unsupported(self.current().span.clone(), "This language feature"));
        }
        Err(self.error("Expected a function declaration"))
    }

    fn parse_function(
        &mut self,
        exported: bool,
        declaration_start: Option<Span>,
    ) -> Result<Function, ParseError> {
        let async_span = self.eat_keyword("async").map(|token| token.span);
        let asynchronous = async_span.is_some();
        let fn_span = self.expect_keyword("fn")?.span;
        let name = self.parse_identifier()?;
        let type_parameters = self.parse_generics()?;
        self.expect_symbol(Symbol::LParen)?;
        let mut parameters = Vec::new();
        let mut defaults = Vec::new();
        if !self.at_symbol(Symbol::RParen) {
            loop {
                let parameter_name = self.parse_identifier()?;
                self.expect_symbol(Symbol::Colon)?;
                let ty = self.parse_type()?;
                let default = if self.eat_symbol(Symbol::Equal).is_some() {
                    let value = self.parse_expression(0)?;
                    if let Some(span) = sugar::literal_out_of_range(&value) {
                        return Err(sugar::range_error(span));
                    }
                    let valid = sugar::default_type(&value) == Some(ty.name.as_str());
                    if !valid || value.span.end - value.span.start > 1024 {
                        return Err(self.error_previous(
                            "Expected a matching scalar expression of at most 1024 bytes",
                        ));
                    }
                    Some(value)
                } else {
                    if matches!(defaults.last(), Some(Some(_))) {
                        return Err(self.error_previous("Required parameter after a default"));
                    }
                    None
                };
                defaults.push(default);
                let parameter = Parameter {
                    span: cover(&parameter_name.span, &ty.span),
                    name: parameter_name,
                    ty,
                };
                parameters.push(parameter);
                if self.eat_symbol(Symbol::Comma).is_none() {
                    break;
                }
                if self.at_symbol(Symbol::RParen) {
                    break;
                }
            }
        }
        self.expect_symbol(Symbol::RParen)?;
        let return_type = if self.eat_symbol(Symbol::ThinArrow).is_some()
            || (!self.at_symbol(Symbol::LBrace)
                && !self.at_symbol(Symbol::Equal)
                && !matches!(&self.current().kind, TokenKind::Identifier(s) if s == "effects"
                    && self.tokens.get(self.position + 1).is_some_and(|t| t.kind == TokenKind::Symbol(Symbol::LParen))))
        {
            Some(self.parse_type()?)
        } else {
            None
        };
        let mut effects = Vec::new();
        if matches!(&self.current().kind, TokenKind::Identifier(name) if name == "effects") {
            self.advance();
            self.expect_symbol(Symbol::LParen)?;
            if !self.at_symbol(Symbol::RParen) {
                loop {
                    effects.push(self.parse_identifier()?);
                    if self.eat_symbol(Symbol::Comma).is_none() || self.at_symbol(Symbol::RParen) {
                        break;
                    }
                }
            }
            self.expect_symbol(Symbol::RParen)?;
        }
        let body = if let Some(equal) = self.eat_symbol(Symbol::Equal) {
            let tail = self.parse_expression(0)?;
            let end = self.eat_symbol(Symbol::Semicolon);
            let span = cover(&equal.span, end.as_ref().map_or(&tail.span, |t| &t.span));
            Block {
                statements: Vec::new(),
                nesting: self.nested_depth(std::iter::once(tail.nesting), &span)?,
                tail: Some(Box::new(tail)),
                span,
            }
        } else {
            self.parse_block()?
        };
        let span = cover(
            declaration_start
                .as_ref()
                .or(async_span.as_ref())
                .unwrap_or(&fn_span),
            &body.span,
        );
        Ok(Function {
            defaults,
            exported,
            asynchronous,
            name,
            type_parameters,
            parameters,
            return_type,
            effects,
            body,
            span,
        })
    }

    fn parse_generics(&mut self) -> Result<Vec<TypeParameter>, ParseError> {
        let mut parameters = Vec::new();
        if let Some(open) = self.eat_symbol(Symbol::Less) {
            self.type_brackets.push(open.span.start);
            loop {
                let name = self.parse_identifier()?;
                let bound = if self.eat_symbol(Symbol::Colon).is_some() {
                    Some(self.parse_identifier()?)
                } else {
                    None
                };
                parameters.push(TypeParameter {
                    name: name.name,
                    span: name.span,
                    bound,
                });
                if self.eat_symbol(Symbol::Comma).is_none() || self.at_symbol(Symbol::Greater) {
                    break;
                }
            }
            let close = self.expect_symbol(Symbol::Greater)?.span;
            self.type_brackets.push(close.start);
        }
        Ok(parameters)
    }

    fn parse_type(&mut self) -> Result<Type, ParseError> {
        if self.depth >= MAX_NESTING {
            return Err(resource_error(self.current().span.clone()));
        }
        self.depth += 1;
        let result = self.parse_type_inner();
        self.depth -= 1;
        result
    }

    fn parse_type_inner(&mut self) -> Result<Type, ParseError> {
        if self.at_eof() {
            return Err(self.error("Expected a type name"));
        }
        if let Some(open) = self.eat_symbol(Symbol::LParen) {
            if let Some(close) = self.eat_symbol(Symbol::RParen) {
                let span = cover(&open.span, &close.span);
                return Ok(Type {
                    name: "unit".to_owned(),
                    arguments: Vec::new(),
                    name_span: span.clone(),
                    span,
                });
            }
            let first = self.parse_type()?;
            if self.eat_symbol(Symbol::Comma).is_none() {
                let close = self.expect_symbol(Symbol::RParen)?.span;
                let mut grouped = first;
                grouped.span = cover(&open.span, &close);
                return Ok(grouped);
            }
            let mut elements = vec![first];
            while !self.at_symbol(Symbol::RParen) {
                elements.push(self.parse_type()?);
                if self.eat_symbol(Symbol::Comma).is_none() {
                    break;
                }
            }
            let close = self.expect_symbol(Symbol::RParen)?.span;
            let span = cover(&open.span, &close);
            return Ok(Type {
                name: "$tuple".to_owned(),
                arguments: elements,
                name_span: span.clone(),
                span,
            });
        }
        if let Some(start) = self.eat_keyword("fn") {
            let start = start.span;
            self.expect_symbol(Symbol::LParen)?;
            let mut arguments = Vec::new();
            if !self.at_symbol(Symbol::RParen) {
                loop {
                    arguments.push(self.parse_type()?);
                    if self.eat_symbol(Symbol::Comma).is_none() || self.at_symbol(Symbol::RParen) {
                        break;
                    }
                }
            }
            self.expect_symbol(Symbol::RParen)?;
            self.expect_symbol(Symbol::ThinArrow)?;
            let result = self.parse_type()?;
            let span = cover(&start, &result.span);
            arguments.push(result);
            return Ok(Type {
                name: "fn".to_owned(),
                arguments,
                name_span: span.clone(),
                span,
            });
        }
        let token = self.advance().clone();
        let name = match token.kind {
            TokenKind::Identifier(name) => name,
            TokenKind::Keyword(name)
                if matches!(name.as_str(), "int" | "float" | "bool" | "string" | "unit") =>
            {
                name
            }
            TokenKind::Keyword(ref keyword) if is_null(keyword) => {
                return Err(no_null(
                    keyword,
                    "Use `Option<T>` for a value that can be missing",
                    token.span,
                ));
            }
            TokenKind::Keyword(_) if is_unsupported_keyword(&token) => {
                return Err(self.unsupported(token.span, "This language feature"));
            }
            _ => return Err(self.error_previous("Expected a type name")),
        };
        let mut arguments = Vec::new();
        let name_span = token.span;
        let mut span = name_span.clone();
        if let Some(open) = self.eat_symbol(Symbol::Less) {
            self.type_brackets.push(open.span.start);
            loop {
                arguments.push(self.parse_type()?);
                if self.eat_symbol(Symbol::Comma).is_none() || self.at_symbol(Symbol::Greater) {
                    break;
                }
            }
            let close = self.expect_symbol(Symbol::Greater)?.span;
            self.type_brackets.push(close.start);
            span = cover(&span, &close);
        }
        Ok(Type {
            name,
            arguments,
            name_span,
            span,
        })
    }

    fn parse_identifier(&mut self) -> Result<Identifier, ParseError> {
        match &self.current().kind {
            TokenKind::Identifier(name) => {
                let identifier = Identifier {
                    name: name.clone(),
                    span: self.current().span.clone(),
                };
                self.advance();
                Ok(identifier)
            }
            _ => Err(self.error("Expected a name")),
        }
    }

    fn parse_block(&mut self) -> Result<Block, ParseError> {
        let open = self.expect_symbol(Symbol::LBrace)?.span;
        let mut statements = Vec::new();
        let mut tail = None;
        let mut child_nesting = 0;

        while !self.at_symbol(Symbol::RBrace) && !self.at_eof() {
            if self.at_keyword("while") || self.at_keyword("for") {
                let statement = self.parse_loop_statement()?;
                child_nesting = child_nesting.max(statement_nesting(&statement));
                statements.push(statement);
                continue;
            }
            if self.at_keyword("break") || self.at_keyword("continue") {
                let token = self.advance().clone();
                let kind = if token.kind == TokenKind::Keyword("break".into()) {
                    StatementKind::Break
                } else {
                    StatementKind::Continue
                };
                let end = self.statement_end()?;
                statements.push(Statement {
                    kind,
                    span: cover(&token.span, &end),
                });
                continue;
            }
            if self.at_keyword("let")
                || (self.word("var")
                    && matches!(
                        self.tokens[self.position + 1].kind,
                        TokenKind::Identifier(_)
                    ))
            {
                if self.at_keyword("let")
                    && self.tokens[self.position + 1].kind == TokenKind::Symbol(Symbol::LBrace)
                {
                    for stmt in self.record_bindings()? {
                        child_nesting = child_nesting.max(statement_nesting(&stmt));
                        statements.push(stmt);
                    }
                    continue;
                }
                let statement = self.parse_let_statement()?;
                child_nesting = child_nesting.max(statement_nesting(&statement));
                statements.push(statement);
                continue;
            }
            if self.at_keyword("return") || (self.word("fail") && self.prefix_argument()) {
                let statement = self.parse_return_statement()?;
                child_nesting = child_nesting.max(statement_nesting(&statement));
                statements.push(statement);
                continue;
            }

            let expression = self.parse_expression(0)?;
            let compound = match self.current().kind {
                TokenKind::Symbol(Symbol::PlusAssign) => Some(Symbol::Plus),
                TokenKind::Symbol(Symbol::MinusAssign) => Some(Symbol::Minus),
                TokenKind::Symbol(Symbol::StarAssign) => Some(Symbol::Star),
                TokenKind::Symbol(Symbol::SlashAssign) => Some(Symbol::Slash),
                _ => None,
            };
            if compound.is_some() || self.at_symbol(Symbol::Equal) {
                self.advance();
                if compound.is_none() && matches!(expression.kind, ExprKind::Tuple(_)) {
                    let updates = self.assign_tuple(expression)?;
                    for statement in updates {
                        child_nesting = child_nesting.max(statement_nesting(&statement));
                        statements.push(statement);
                    }
                    continue;
                }
                let statement = self.assignment(expression, compound)?;
                child_nesting = child_nesting.max(statement_nesting(&statement));
                statements.push(statement);
            } else if let Some(end) = self.eat_symbol(Symbol::Semicolon) {
                let statement = Statement {
                    span: cover(&expression.span, &end.span),
                    kind: StatementKind::Expression(expression),
                };
                child_nesting = child_nesting.max(statement_nesting(&statement));
                statements.push(statement);
            } else if !self.at_symbol(Symbol::RBrace)
                && (matches!(expression.kind, ExprKind::If { .. }) || self.newline())
            {
                self.breaks.push(self.current().span.start);
                let statement = Statement {
                    span: expression.span.clone(),
                    kind: StatementKind::Expression(expression),
                };
                child_nesting = child_nesting.max(statement_nesting(&statement));
                statements.push(statement);
            } else {
                tail = Some(Box::new(expression));
                if !self.at_symbol(Symbol::RBrace) {
                    return Err(self.error("Expected `;` or `}` after expression"));
                }
            }
        }

        let close = self.expect_symbol(Symbol::RBrace)?.span;
        let span = cover(&open, &close);
        child_nesting = child_nesting.max(tail.as_ref().map_or(0, |expression| expression.nesting));
        let nesting = self.nested_depth(std::iter::once(child_nesting), &span)?;
        Ok(Block {
            statements,
            tail,
            span,
            nesting,
        })
    }

    fn pipe_stage(&mut self, left: Expr) -> Result<Expr, ParseError> {
        let name = self.parse_identifier()?;
        let mut labels = Vec::new();
        let mut arguments = vec![left];
        if self.at_symbol(Symbol::LParen) {
            self.parse_arguments(&mut labels, &mut arguments)?;
        }
        let span = cover(&arguments[0].span, &self.previous().span);
        let callee = Expr {
            span: name.span.clone(),
            nesting: 1,
            kind: ExprKind::Name(name),
        };
        Ok(Expr {
            nesting: self.nested_depth(arguments.iter().map(|arg| arg.nesting), &span)?,
            span,
            kind: ExprKind::Call {
                callee: Box::new(callee),
                arguments,
                labels,
            },
        })
    }
    fn range_expr(&mut self, left: Expr) -> Result<Expr, ParseError> {
        let at = self.advance().span.clone();
        let inclusive = self.eat_symbol(Symbol::Equal).is_some();
        let mut end = self.parse_expression(1)?;
        if inclusive {
            let one = Expr {
                span: at.clone(),
                nesting: 1,
                kind: ExprKind::Integer {
                    value: "1".into(),
                    literal_span: at.clone(),
                },
            };
            end = Expr {
                span: end.span.clone(),
                nesting: self.nested_depth([end.nesting].into_iter(), &at)?,
                kind: ExprKind::Binary {
                    left: Box::new(end),
                    operator: Symbol::Plus,
                    right: Box::new(one),
                },
            };
        }
        let callee = Expr {
            span: at.clone(),
            nesting: 1,
            kind: ExprKind::Name(Identifier {
                name: "range".into(),
                span: at.clone(),
            }),
        };
        let result = Expr {
            span: cover(&left.span, &end.span),
            nesting: self.nested_depth([left.nesting, end.nesting].into_iter(), &at)?,
            kind: ExprKind::Call {
                callee: Box::new(callee),
                arguments: vec![left, end],
                labels: vec![],
            },
        };
        Ok(result)
    }
    fn assignment(
        &mut self,
        expression: Expr,
        compound: Option<Symbol>,
    ) -> Result<Statement, ParseError> {
        let target_span = expression.span.clone();
        if !matches!(expression.kind, ExprKind::Name(_)) {
            return Err(self.unsupported(target_span, "Assignment to fields or indexes"));
        }
        let mut value = self.parse_expression(0)?;
        if let Some(operator) = compound {
            value = Expr {
                span: cover(&expression.span, &value.span),
                nesting: self.nested_depth([value.nesting].into_iter(), &expression.span)?,
                kind: ExprKind::Binary {
                    left: Box::new(expression.clone()),
                    operator,
                    right: Box::new(value),
                },
            };
        }
        let end = self.statement_end()?;
        let statement = Statement {
            span: cover(&expression.span, &end),
            kind: StatementKind::Assign {
                target: expression,
                value,
            },
        };
        Ok(statement)
    }
    fn parse_let_statement(&mut self) -> Result<Statement, ParseError> {
        let var = self.word("var");
        let start = self.advance().span.clone();
        let mutable = var || self.eat_keyword("mut").is_some();
        if self.at_symbol(Symbol::LParen) {
            if mutable {
                return Err(self.error("Mutable tuple destructuring is not supported"));
            }
            let pattern = self.parse_pattern()?;
            let annotation = if self.eat_symbol(Symbol::Colon).is_some() {
                Some(self.parse_type()?)
            } else {
                None
            };
            self.expect_symbol(Symbol::Equal)?;
            let value = self.parse_expression(0)?;
            let end = self.statement_end()?;
            return Ok(Statement {
                span: cover(&start, &end),
                kind: StatementKind::LetPattern {
                    pattern,
                    annotation,
                    value,
                },
            });
        }
        let name = self.parse_identifier()?;
        let annotation = if self.eat_symbol(Symbol::Colon).is_some() {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect_symbol(Symbol::Equal)?;
        let value = self.parse_expression(0)?;
        let end = self.statement_end()?;
        Ok(Statement {
            span: cover(&start, &end),
            kind: StatementKind::Let {
                name,
                mutable,
                annotation,
                value,
            },
        })
    }

    fn parse_loop_statement(&mut self) -> Result<Statement, ParseError> {
        // Block recursion also needs the parser's depth guard: empty nested loops
        // must not bypass the expression nesting budget.
        if self.depth >= MAX_NESTING {
            return Err(resource_error(self.current().span.clone()));
        }
        self.depth += 1;
        let result = self.parse_loop_statement_inner();
        self.depth -= 1;
        result
    }

    fn parse_loop_statement_inner(&mut self) -> Result<Statement, ParseError> {
        let token = self.advance().clone();
        let grouped = self.grouped_header();
        let header = if token.kind == TokenKind::Keyword("while".into()) {
            (None, self.header_expression(grouped)?)
        } else {
            let name = self.parse_identifier()?;
            self.expect_keyword("in")?;
            (Some(name), self.header_expression(grouped)?)
        };
        let body = self.parse_block()?;
        let end = self
            .eat_symbol(Symbol::Semicolon)
            .map_or_else(|| body.span.clone(), |token| token.span);
        let kind = match header {
            (Some(name), iterable) => StatementKind::For {
                name,
                iterable,
                body,
            },
            (None, condition) => StatementKind::While { condition, body },
        };
        Ok(Statement {
            kind,
            span: cover(&token.span, &end),
        })
    }

    fn parse_return_statement(&mut self) -> Result<Statement, ParseError> {
        let fail = self.word("fail");
        let start = self.advance().span.clone();
        let value = if fail {
            Some(self.failure(&start)?)
        } else if self.at_symbol(Symbol::Semicolon) || self.at_symbol(Symbol::RBrace) {
            None
        } else {
            Some(self.parse_expression(0)?)
        };
        let end = self.statement_end()?;
        Ok(Statement {
            span: cover(&start, &end),
            kind: StatementKind::Return(value),
        })
    }

    fn parse_expression(&mut self, min_binding_power: u8) -> Result<Expr, ParseError> {
        let mut comparison_seen = false;
        self.parse_expression_with_comparison(
            min_binding_power,
            &mut comparison_seen,
            min_binding_power == 0,
        )
    }

    fn parse_expression_with_comparison(
        &mut self,
        min_binding_power: u8,
        comparison_seen: &mut bool,
        allow_arrow: bool,
    ) -> Result<Expr, ParseError> {
        if self.depth >= MAX_NESTING {
            return Err(resource_error(self.current().span.clone()));
        }
        self.depth += 1;
        let result = self.parse_expression_inner(min_binding_power, comparison_seen, allow_arrow);
        self.depth -= 1;
        result
    }

    fn parse_expression_inner(
        &mut self,
        min_binding_power: u8,
        comparison_seen: &mut bool,
        allow_arrow: bool,
    ) -> Result<Expr, ParseError> {
        // Finish recursive primaries before allocating the larger postfix and
        // binary parsing frame. Deeply nested blocks otherwise retain both.
        let left = if let Some(token) = self.eat_keyword("if") {
            self.parse_if_expression(token.span)?
        } else if let Some(token) = self.eat_keyword("match") {
            self.parse_match_expression(token.span)?
        } else {
            self.parse_prefix_or_primary(comparison_seen, allow_arrow)?
        };
        self.parse_expression_tail(left, min_binding_power, comparison_seen)
    }

    fn parse_expression_tail(
        &mut self,
        mut left: Expr,
        min_binding_power: u8,
        comparison_seen: &mut bool,
    ) -> Result<Expr, ParseError> {
        loop {
            if self.at_symbol(Symbol::LBrace)
                && (!self.header
                    || self
                        .tokens
                        .get(self.position + 2)
                        .is_some_and(|t| t.kind == TokenKind::Symbol(Symbol::Colon))
                    || self.tokens[self.position + 1].kind == TokenKind::Symbol(Symbol::Ellipsis))
            {
                if let ExprKind::Name(name) = &left.kind {
                    if left.span == name.span {
                        let name = name.clone();
                        self.advance();
                        let base = if self.eat_symbol(Symbol::Ellipsis).is_some() {
                            let base = self.parse_expression(0)?;
                            self.expect_symbol(Symbol::Comma)?;
                            Some(Box::new(base))
                        } else {
                            None
                        };
                        let mut fields = Vec::new();
                        while !self.at_symbol(Symbol::RBrace) {
                            let field = self.parse_identifier()?;
                            self.expect_symbol(Symbol::Colon)?;
                            fields.push((field, self.parse_expression(0)?));
                            if self.eat_symbol(Symbol::Comma).is_none() {
                                break;
                            }
                        }
                        if base.is_some() && fields.is_empty() {
                            return Err(self.error("Record update requires a replacement field"));
                        }
                        let end = self.expect_symbol(Symbol::RBrace)?.span;
                        let span = cover(&left.span, &end);
                        let nesting = self.nested_depth(
                            base.iter()
                                .map(|base| base.nesting)
                                .chain(fields.iter().map(|(_, value)| value.nesting)),
                            &span,
                        )?;
                        left = Expr {
                            span,
                            nesting,
                            kind: ExprKind::Record { name, base, fields },
                        };
                        continue;
                    }
                }
            }
            if self.at_symbol(Symbol::LParen) {
                let mut labels = Vec::new();
                let mut arguments = Vec::new();
                self.parse_arguments(&mut labels, &mut arguments)?;
                let end = self.previous().span.clone();
                let span = cover(&left.span, &end);
                let nesting = self.nested_depth(
                    std::iter::once(left.nesting)
                        .chain(arguments.iter().map(|argument| argument.nesting)),
                    &span,
                )?;
                left = Expr {
                    span,
                    nesting,
                    kind: ExprKind::Call {
                        labels,
                        callee: Box::new(left),
                        arguments,
                    },
                };
                continue;
            }
            if min_binding_power == 0 && self.eat_symbol(Symbol::Pipe).is_some() {
                left = self.pipe_stage(left)?;
                continue;
            }
            if min_binding_power == 0 && self.at_symbol(Symbol::DotDot) {
                left = self.range_expr(left)?;
                continue;
            }
            if self.eat_symbol(Symbol::Dot).is_some() {
                let name = self.parse_identifier()?;
                let span = cover(&left.span, &name.span);
                let nesting = self.nested_depth(std::iter::once(left.nesting), &span)?;
                left = Expr {
                    span,
                    nesting,
                    kind: ExprKind::Member {
                        object: Box::new(left),
                        name,
                    },
                };
                continue;
            }
            if self.at_symbol(Symbol::LBracket) {
                let new_line = self.newline();
                let bracket = self.advance().span.clone();
                let new_line = new_line.then_some(bracket);
                if let Some(bracket) = &new_line {
                    if self.at_symbol(Symbol::RBracket) {
                        return Err(list_as_index(bracket));
                    }
                }
                let index = self.parse_expression(0)?;
                if let Some(bracket) = &new_line {
                    if self.at_symbol(Symbol::Comma) {
                        return Err(list_as_index(bracket));
                    }
                }
                let end = self.expect_symbol(Symbol::RBracket)?.span;
                let span = cover(&left.span, &end);
                let nesting =
                    self.nested_depth([left.nesting, index.nesting].into_iter(), &span)?;
                left = Expr {
                    span,
                    nesting,
                    kind: ExprKind::Index {
                        object: Box::new(left),
                        index: Box::new(index),
                        new_line,
                    },
                };
                continue;
            }
            if self.at_symbol(Symbol::Question)
                && self.tokens[self.position + 1].kind == TokenKind::Symbol(Symbol::Question)
                // `a? ?? b` propagates, then falls back.
                && self.tokens[self.position + 1].span.start == self.current().span.end
            {
                if min_binding_power != 0 {
                    break;
                }
                left = self.coalesce(left)?;
                continue;
            }
            if min_binding_power < AWAIT_POWER && self.eat_symbol(Symbol::Question).is_some() {
                let end = self.previous().span.clone();
                let span = cover(&left.span, &end);
                let nesting = self.nested_depth(std::iter::once(left.nesting), &span)?;
                left = Expr {
                    span,
                    nesting,
                    kind: ExprKind::Propagate(Box::new(left)),
                };
                continue;
            }

            let operator = match &self.current().kind {
                TokenKind::Symbol(op) => *op,
                TokenKind::Identifier(s) if s == "and" => Symbol::AndAnd,
                TokenKind::Identifier(s) if s == "or" => Symbol::OrOr,
                _ => break,
            };
            let Some((left_power, right_power)) = binary_binding_power(operator) else {
                break;
            };
            if left_power < min_binding_power {
                break;
            }

            if is_comparison(operator) {
                if *comparison_seen {
                    return Err(self.error("Comparison operators cannot be chained"));
                }
                *comparison_seen = true;
            }
            let operator_span = self.advance().span.clone();
            let right = if matches!(operator, Symbol::AndAnd | Symbol::OrOr) {
                self.parse_expression(right_power)?
            } else {
                self.parse_expression_with_comparison(right_power, comparison_seen, false)?
            };
            let span = cover(&left.span, &right.span);
            let nesting =
                self.nested_depth([left.nesting, right.nesting].into_iter(), &operator_span)?;
            left = Expr {
                span,
                nesting,
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    operator,
                    right: Box::new(right),
                },
            };
        }
        Ok(left)
    }

    fn parse_prefix_or_primary(
        &mut self,
        comparison_seen: &mut bool,
        allow_arrow: bool,
    ) -> Result<Expr, ParseError> {
        if let Some(token) = self.eat_keyword("await") {
            let operand =
                self.parse_expression_with_comparison(AWAIT_POWER, comparison_seen, false)?;
            let span = cover(&token.span, &operand.span);
            let nesting = self.nested_depth(std::iter::once(operand.nesting), &span)?;
            return Ok(Expr {
                span,
                nesting,
                kind: ExprKind::Await(Box::new(operand)),
            });
        }
        if let Some(token) = self.eat_keyword("try") {
            return self.attempt(token.span);
        }
        if self.word("f") && matches!(self.tokens[self.position + 1].kind, TokenKind::String(_)) {
            return self.interpolate();
        }
        let unary = match self.current().kind {
            TokenKind::Symbol(op @ (Symbol::Minus | Symbol::Bang)) => Some(op),
            _ if self.word("not") && self.prefix_argument() => Some(Symbol::Bang),
            _ => None,
        };
        if let Some(operator) = unary {
            let start = self.advance().span.clone();
            if !matches!(
                self.tokens[self.position - 1].kind,
                TokenKind::Identifier(_)
            ) {
                self.negations.push(start.start);
            }
            let operand = self.parse_expression_with_comparison(13, comparison_seen, false)?;
            let span = cover(&start, &operand.span);
            let nesting = self.nested_depth(std::iter::once(operand.nesting), &span)?;
            return Ok(Expr {
                span,
                nesting,
                kind: ExprKind::Unary {
                    operator,
                    operand: Box::new(operand),
                },
            });
        }

        if allow_arrow
            && matches!(self.current().kind, TokenKind::Identifier(_))
            && self.tokens[self.position + 1].kind == TokenKind::Symbol(Symbol::FatArrow)
        {
            let name = self.parse_identifier()?;
            return self.arrow_body(name.span.clone(), vec![Self::inferred_parameter(name)]);
        }
        let token = self.advance().clone();
        match token.kind {
            TokenKind::Eof => Err(self.error("Expected an expression")),
            TokenKind::Integer(value) => Ok(Expr {
                kind: ExprKind::Integer {
                    value,
                    literal_span: token.span.clone(),
                },
                span: token.span,
                nesting: 1,
            }),
            TokenKind::Float(value) => Ok(Expr {
                kind: ExprKind::Float {
                    value,
                    literal_span: token.span.clone(),
                },
                span: token.span,
                nesting: 1,
            }),
            TokenKind::String(value) => Ok(Expr {
                kind: ExprKind::String(value),
                span: token.span,
                nesting: 1,
            }),
            TokenKind::Identifier(name) => Ok(Expr {
                span: token.span.clone(),
                nesting: 1,
                kind: ExprKind::Name(Identifier {
                    name,
                    span: token.span,
                }),
            }),
            TokenKind::Keyword(ref keyword) if keyword == "true" || keyword == "false" => {
                Ok(Expr {
                    kind: ExprKind::Bool(keyword == "true"),
                    span: token.span,
                    nesting: 1,
                })
            }
            TokenKind::Keyword(ref keyword) if keyword == "async" => Err(ParseError {
                code: "UBI0041".to_owned(),
                message: "Async is only supported on named function declarations".to_owned(),
                primary: token.span,
            }),
            TokenKind::Keyword(ref keyword) if is_null(keyword) => {
                Err(no_null(keyword, "Use `Option.None`", token.span))
            }
            TokenKind::Keyword(_) if is_unsupported_keyword(&token) => {
                Err(self.unsupported(token.span, "This language feature"))
            }
            TokenKind::Symbol(Symbol::LParen)
                if allow_arrow && self.after_parentheses(Symbol::FatArrow) =>
            {
                self.parse_arrow_expression(token.span)
            }
            TokenKind::Symbol(Symbol::LParen) => {
                if let Some(close) = self.eat_symbol(Symbol::RParen) {
                    return Ok(Expr {
                        kind: ExprKind::Unit,
                        span: cover(&token.span, &close.span),
                        nesting: 1,
                    });
                }
                let first = self.parse_expression(0)?;
                if self.eat_symbol(Symbol::Comma).is_none() {
                    let close = self.expect_symbol(Symbol::RParen)?.span;
                    let mut grouped = first;
                    grouped.span = cover(&token.span, &close);
                    return Ok(grouped);
                }
                let mut elements = vec![first];
                while !self.at_symbol(Symbol::RParen) {
                    elements.push(self.parse_expression(0)?);
                    if self.eat_symbol(Symbol::Comma).is_none() {
                        break;
                    }
                }
                let close = self.expect_symbol(Symbol::RParen)?.span;
                let span = cover(&token.span, &close);
                let nesting =
                    self.nested_depth(elements.iter().map(|element| element.nesting), &span)?;
                Ok(Expr {
                    kind: ExprKind::Tuple(elements),
                    span,
                    nesting,
                })
            }
            TokenKind::Symbol(Symbol::LBrace) => {
                self.position -= 1;
                let block = self.parse_block()?;
                let span = block.span.clone();
                let nesting = self.nested_depth(std::iter::once(block.nesting), &span)?;
                Ok(Expr {
                    span,
                    nesting,
                    kind: ExprKind::Block(block),
                })
            }
            TokenKind::Symbol(Symbol::LBracket) => {
                if self.at_keyword("for") {
                    return self.comprehension(token.span);
                }
                let mut values = Vec::new();
                while !self.at_symbol(Symbol::RBracket) {
                    values.push(self.parse_expression(0)?);
                    if self.eat_symbol(Symbol::Comma).is_none() {
                        break;
                    }
                }
                let end = self.expect_symbol(Symbol::RBracket)?.span;
                let span = cover(&token.span, &end);
                let nesting = self.nested_depth(values.iter().map(|value| value.nesting), &span)?;
                Ok(Expr {
                    kind: ExprKind::List(values),
                    span,
                    nesting,
                })
            }
            TokenKind::Symbol(Symbol::Underscore) => {
                Err(self.error_previous("Expected an expression"))
            }
            _ => Err(self.error_previous("Expected an expression")),
        }
    }

    fn parse_if_expression(&mut self, start: Span) -> Result<Expr, ParseError> {
        let grouped = self.grouped_header();
        let condition = self.header_expression(grouped)?;
        let then_branch = self.parse_block()?;
        let has_else = self.eat_keyword("else").is_some();
        let else_branch = if !has_else {
            let mut span = then_branch.span.clone();
            span.start = span.end;
            Expr {
                kind: ExprKind::Unit,
                span,
                nesting: 1,
            }
        } else if self.at_keyword("if") {
            self.parse_expression(0)?
        } else {
            let block = self.parse_block()?;
            let span = block.span.clone();
            let nesting = self.nested_depth(std::iter::once(block.nesting), &span)?;
            Expr {
                span,
                nesting,
                kind: ExprKind::Block(block),
            }
        };
        let span = cover(&start, &else_branch.span);
        let nesting = self.nested_depth(
            [condition.nesting, then_branch.nesting, else_branch.nesting].into_iter(),
            &span,
        )?;
        Ok(Expr {
            span,
            nesting,
            kind: ExprKind::If {
                condition: Box::new(condition),
                then_branch,
                else_branch: Box::new(else_branch),
            },
        })
    }

    fn inferred_parameter(name: Identifier) -> Parameter {
        Parameter {
            span: name.span.clone(),
            ty: Type {
                name: "$item".into(),
                arguments: vec![],
                span: name.span.clone(),
                name_span: name.span.clone(),
            },
            name,
        }
    }

    fn arrow_parameter(&mut self) -> Result<Parameter, ParseError> {
        let name = self.parse_identifier()?;
        if self.eat_symbol(Symbol::Colon).is_none() {
            return Ok(Self::inferred_parameter(name));
        }
        let ty = self.parse_type()?;
        Ok(Parameter {
            span: cover(&name.span, &ty.span),
            name,
            ty,
        })
    }

    fn parse_arrow_expression(&mut self, start: Span) -> Result<Expr, ParseError> {
        let mut parameters = Vec::new();
        while !self.at_symbol(Symbol::RParen) {
            parameters.push(self.arrow_parameter()?);
            if self.eat_symbol(Symbol::Comma).is_none() {
                break;
            }
        }
        self.expect_symbol(Symbol::RParen)?;
        self.arrow_body(start, parameters)
    }

    fn arrow_body(&mut self, start: Span, parameters: Vec<Parameter>) -> Result<Expr, ParseError> {
        self.expect_symbol(Symbol::FatArrow)?;
        let body = self.parse_expression(0)?;
        let span = cover(&start, &body.span);
        let nesting = self.nested_depth(std::iter::once(body.nesting), &span)?;
        Ok(Expr {
            kind: ExprKind::Arrow {
                parameters,
                body: Box::new(body),
            },
            span,
            nesting,
        })
    }

    fn parse_match_expression(&mut self, start: Span) -> Result<Expr, ParseError> {
        if !self.at_symbol(Symbol::LParen) {
            return Err(self.error("Expected `(`. Write `match (value) { ... }`"));
        }
        self.expect_symbol(Symbol::LParen)?;
        let subject = self.parse_expression(0)?;
        self.expect_symbol(Symbol::RParen)?;
        self.expect_symbol(Symbol::LBrace)?;
        let mut arms = Vec::new();
        while !self.at_symbol(Symbol::RBrace) {
            let pattern = self.parse_pattern()?;
            let guard = if self.eat_keyword("if").is_some() {
                self.expect_symbol(Symbol::LParen)?;
                let expression = self.parse_expression(0)?;
                self.expect_symbol(Symbol::RParen)?;
                Some(expression)
            } else {
                None
            };
            self.expect_symbol(Symbol::FatArrow)?;
            let body = self.parse_expression(0)?;
            arms.push(MatchArm {
                span: cover(&pattern.span, &body.span),
                pattern,
                guard,
                body,
            });
            if self.eat_symbol(Symbol::Comma).is_none() {
                break;
            }
        }
        if arms.is_empty() {
            return Err(self.error("Match requires at least one arm"));
        }
        let end = self.expect_symbol(Symbol::RBrace)?.span;
        let span = cover(&start, &end);
        let nesting = self.nested_depth(
            std::iter::once(subject.nesting).chain(arms.iter().flat_map(|arm| {
                std::iter::once(arm.body.nesting).chain(arm.guard.iter().map(|guard| guard.nesting))
            })),
            &span,
        )?;
        Ok(Expr {
            kind: ExprKind::Match {
                subject: Box::new(subject),
                arms,
            },
            span,
            nesting,
        })
    }

    fn parse_pattern(&mut self) -> Result<Pattern, ParseError> {
        if self.depth >= MAX_NESTING {
            return Err(resource_error(self.current().span.clone()));
        }
        self.depth += 1;
        let result = self.parse_pattern_inner();
        self.depth -= 1;
        result
    }

    fn parse_pattern_inner(&mut self) -> Result<Pattern, ParseError> {
        let token = self.advance().clone();
        let mut span = token.span.clone();
        let kind = match token.kind {
            TokenKind::Symbol(Symbol::Underscore) => PatternKind::Wildcard,
            TokenKind::Integer(value) => PatternKind::Integer(value),
            TokenKind::Symbol(Symbol::Minus) => {
                self.negations.push(span.start);
                let number = self.advance().clone();
                let TokenKind::Integer(value) = number.kind else {
                    return Err(self.error_previous("Expected an integer pattern"));
                };
                span = cover(&span, &number.span);
                PatternKind::Integer(format!("-{value}"))
            }
            TokenKind::String(value) => PatternKind::String(value),
            TokenKind::Keyword(name) if name == "true" || name == "false" => {
                PatternKind::Bool(name == "true")
            }
            TokenKind::Identifier(name) if name == "Option" && self.at_symbol(Symbol::Dot) => {
                self.advance();
                let variant = self.parse_identifier()?;
                match variant.name.as_str() {
                    "None" => {
                        span = cover(&span, &variant.span);
                        PatternKind::None
                    }
                    "Some" => {
                        self.expect_symbol(Symbol::LParen)?;
                        let inner = self.parse_pattern()?;
                        self.eat_symbol(Symbol::Comma);
                        let end = self.expect_symbol(Symbol::RParen)?.span;
                        span = cover(&span, &end);
                        PatternKind::Some(Box::new(inner))
                    }
                    _ => return Err(self.error_previous("Expected Option.Some or Option.None")),
                }
            }
            TokenKind::Identifier(qualifier) if self.at_symbol(Symbol::Dot) => {
                let qualifier = Identifier {
                    name: qualifier,
                    span: token.span,
                };
                self.advance();
                let name = self.parse_identifier()?;
                span = cover(&span, &name.span);
                let called = self.eat_symbol(Symbol::LParen).is_some();
                let mut payloads = Vec::new();
                if called {
                    if !self.at_symbol(Symbol::RParen) {
                        loop {
                            payloads.push(self.parse_pattern()?);
                            if self.eat_symbol(Symbol::Comma).is_none()
                                || self.at_symbol(Symbol::RParen)
                            {
                                break;
                            }
                        }
                    }
                    let end = self.expect_symbol(Symbol::RParen)?.span;
                    span = cover(&span, &end);
                }
                PatternKind::Variant {
                    qualifier,
                    name,
                    payloads,
                    called,
                }
            }
            TokenKind::Identifier(ref name)
                if self.at_symbol(Symbol::LParen) && full_case_name(name).is_some() =>
            {
                let case = full_case_name(name).unwrap_or_default();
                return Err(self.error_previous(&format!("Write `{case}` in a pattern")));
            }
            TokenKind::Keyword(ref keyword) if is_null(keyword) => {
                return Err(no_null(keyword, "Use `Option.None`", token.span));
            }
            TokenKind::Identifier(name) => PatternKind::Binding(Identifier {
                name,
                span: span.clone(),
            }),
            TokenKind::Symbol(Symbol::LParen) => {
                return self.parse_parenthesized_pattern(span);
            }
            _ => return Err(self.error_previous("Expected a pattern")),
        };
        Ok(Pattern { kind, span })
    }

    fn parse_parenthesized_pattern(&mut self, open: Span) -> Result<Pattern, ParseError> {
        if let Some(close) = self.eat_symbol(Symbol::RParen) {
            return Ok(Pattern {
                kind: PatternKind::Tuple(Vec::new()),
                span: cover(&open, &close.span),
            });
        }
        let first = self.parse_pattern()?;
        if self.eat_symbol(Symbol::Comma).is_none() {
            let close = self.expect_symbol(Symbol::RParen)?.span;
            let mut grouped = first;
            grouped.span = cover(&open, &close);
            return Ok(grouped);
        }
        let mut elements = vec![first];
        while !self.at_symbol(Symbol::RParen) {
            elements.push(self.parse_pattern()?);
            if self.eat_symbol(Symbol::Comma).is_none() {
                break;
            }
        }
        let close = self.expect_symbol(Symbol::RParen)?.span;
        Ok(Pattern {
            kind: PatternKind::Tuple(elements),
            span: cover(&open, &close),
        })
    }

    fn parse_arguments(
        &mut self,
        labels: &mut Vec<Identifier>,
        arguments: &mut Vec<Expr>,
    ) -> Result<(), ParseError> {
        self.expect_symbol(Symbol::LParen)?;
        if !self.at_symbol(Symbol::RParen) {
            loop {
                if matches!(self.current().kind, TokenKind::Identifier(_))
                    && self.tokens[self.position + 1].kind == TokenKind::Symbol(Symbol::Colon)
                {
                    labels.push(self.parse_identifier()?);
                    self.advance();
                } else if !labels.is_empty() {
                    return Err(self.error("Positional argument after named argument"));
                }
                arguments.push(self.parse_expression(0)?);
                if self.eat_symbol(Symbol::Comma).is_none() {
                    break;
                }
                if self.at_symbol(Symbol::RParen) {
                    break;
                }
            }
        }
        self.expect_symbol(Symbol::RParen)?;
        Ok(())
    }

    fn grouped_header(&mut self) -> bool {
        if self.eat_symbol(Symbol::LParen).is_none() {
            return false;
        }
        if self.after_parentheses(Symbol::LBrace) {
            return true;
        }
        // A grouped subexpression may start a longer bare condition.
        self.position -= 1;
        false
    }
    fn after_parentheses(&self, symbol: Symbol) -> bool {
        let mut depth = 1usize;
        for (index, token) in self.tokens.iter().enumerate().skip(self.position) {
            match token.kind {
                TokenKind::Symbol(Symbol::LParen) => depth += 1,
                TokenKind::Symbol(Symbol::RParen) => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return self
                            .tokens
                            .get(index + 1)
                            .is_some_and(|next| next.kind == TokenKind::Symbol(symbol));
                    }
                }
                TokenKind::Eof => return false,
                _ => {}
            }
        }
        false
    }

    fn expect_keyword(&mut self, keyword: &str) -> Result<Token, ParseError> {
        if self.at_keyword(keyword) {
            Ok(self.advance().clone())
        } else {
            Err(self.error(&format!("Expected `{keyword}`")))
        }
    }

    fn expect_symbol(&mut self, symbol: Symbol) -> Result<Token, ParseError> {
        if self.at_symbol(symbol) {
            Ok(self.advance().clone())
        } else {
            Err(self.error(&format!("Expected `{}`", symbol_text(symbol))))
        }
    }

    fn eat_keyword(&mut self, keyword: &str) -> Option<Token> {
        self.at_keyword(keyword).then(|| self.advance().clone())
    }

    fn eat_symbol(&mut self, symbol: Symbol) -> Option<Token> {
        self.at_symbol(symbol).then(|| self.advance().clone())
    }

    fn at_keyword(&self, keyword: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Keyword(value) if value == keyword)
    }

    fn at_symbol(&self, symbol: Symbol) -> bool {
        self.current().kind == TokenKind::Symbol(symbol)
    }

    fn at_eof(&self) -> bool {
        self.current().kind == TokenKind::Eof
    }

    fn current(&self) -> &Token {
        &self.tokens[self.position]
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.position.saturating_sub(1)]
    }

    fn advance(&mut self) -> &Token {
        let current = self.position;
        if !self.at_eof() {
            self.position += 1;
        }
        &self.tokens[current]
    }

    fn error(&self, message: &str) -> ParseError {
        ParseError {
            code: "UBI0002".to_owned(),
            message: message.to_owned(),
            primary: self.current().span.clone(),
        }
    }

    fn error_previous(&self, message: &str) -> ParseError {
        ParseError {
            code: "UBI0002".to_owned(),
            message: message.to_owned(),
            primary: self.previous().span.clone(),
        }
    }

    fn unsupported(&self, span: Span, feature: &str) -> ParseError {
        ParseError {
            code: "UBI0003".to_owned(),
            message: format!("Unsupported in this language profile: {feature}"),
            primary: span,
        }
    }

    fn nested_depth(
        &self,
        child_depths: impl Iterator<Item = usize>,
        span: &Span,
    ) -> Result<usize, ParseError> {
        let depth = child_depths.max().unwrap_or(0) + 1;
        if depth > MAX_NESTING {
            Err(resource_error(span.clone()))
        } else {
            Ok(depth)
        }
    }
}

fn binary_binding_power(symbol: Symbol) -> Option<(u8, u8)> {
    Some(match symbol {
        Symbol::OrOr => (1, 2),
        Symbol::AndAnd => (3, 4),
        Symbol::EqualEqual | Symbol::BangEqual => (5, 6),
        Symbol::Less | Symbol::LessEqual | Symbol::Greater | Symbol::GreaterEqual => (7, 8),
        Symbol::Plus | Symbol::Minus => (9, 10),
        Symbol::Star | Symbol::Slash | Symbol::Percent => (11, 12),
        _ => return None,
    })
}

fn is_comparison(symbol: Symbol) -> bool {
    matches!(
        symbol,
        Symbol::Less
            | Symbol::LessEqual
            | Symbol::Greater
            | Symbol::GreaterEqual
            | Symbol::EqualEqual
            | Symbol::BangEqual
    )
}

fn is_null(keyword: &str) -> bool {
    matches!(keyword, "null" | "undefined")
}

fn no_null(keyword: &str, hint: &str, primary: Span) -> ParseError {
    ParseError {
        code: "UBI0003".to_owned(),
        message: format!("Ubi has no {keyword}. {hint}"),
        primary,
    }
}

/// The full form of a case that other languages write without its enum's name.
pub(crate) fn full_case_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "Some" => "Option.Some(...)",
        "None" => "Option.None",
        "Ok" => "Result.Ok(...)",
        "Err" => "Result.Err(...)",
        _ => return None,
    })
}

fn is_unsupported_keyword(token: &Token) -> bool {
    matches!(
        &token.kind,
        TokenKind::Keyword(keyword)
            if matches!(
                keyword.as_str(),
                "async" | "await" | "throw" | "try" | "catch" | "class"
                    | "new" | "null" | "undefined"
                    | "any" | "as"
            )
    )
}

fn symbol_text(symbol: Symbol) -> &'static str {
    match symbol {
        Symbol::LParen => "(",
        Symbol::RParen => ")",
        Symbol::LBrace => "{",
        Symbol::RBrace => "}",
        Symbol::LBracket => "[",
        Symbol::RBracket => "]",
        Symbol::Comma => ",",
        Symbol::Colon => ":",
        Symbol::Semicolon => ";",
        Symbol::Dot => ".",
        Symbol::Ellipsis => "...",
        Symbol::DotDot => "..",
        Symbol::Pipe => "|>",
        Symbol::PlusAssign => "+=",
        Symbol::MinusAssign => "-=",
        Symbol::StarAssign => "*=",
        Symbol::SlashAssign => "/=",
        Symbol::Underscore => "_",
        Symbol::Plus => "+",
        Symbol::Minus => "-",
        Symbol::Star => "*",
        Symbol::Slash => "/",
        Symbol::Percent => "%",
        Symbol::Bang => "!",
        Symbol::Equal => "=",
        Symbol::EqualEqual => "==",
        Symbol::BangEqual => "!=",
        Symbol::Less => "<",
        Symbol::LessEqual => "<=",
        Symbol::Greater => ">",
        Symbol::GreaterEqual => ">=",
        Symbol::AndAnd => "&&",
        Symbol::OrOr => "||",
        Symbol::ThinArrow => "->",
        Symbol::FatArrow => "=>",
        Symbol::Question => "?",
    }
}

fn cover(first: &Span, last: &Span) -> Span {
    Span {
        source_id: first.source_id.clone(),
        start: first.start,
        end: last.end,
    }
}

fn statement_nesting(statement: &Statement) -> usize {
    match &statement.kind {
        StatementKind::Let { value, .. }
        | StatementKind::LetPattern { value, .. }
        | StatementKind::Expression(value) => value.nesting,
        StatementKind::Assign { target, value } => target.nesting.max(value.nesting),
        StatementKind::Return(value) => value.as_ref().map_or(0, |expression| expression.nesting),
        StatementKind::While { condition, body } => condition.nesting.max(body.nesting),
        StatementKind::For { iterable, body, .. } => iterable.nesting.max(body.nesting),
        StatementKind::Break | StatementKind::Continue => 0,
    }
}

fn resource_error(span: Span) -> ParseError {
    ParseError {
        code: "UBI0090".to_owned(),
        message: "Compiler resource limit exceeded".to_owned(),
        primary: span,
    }
}

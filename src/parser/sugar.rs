//! Surface syntax lowered to ordinary checked expressions.
use super::*;

pub(super) fn default_type(expr: &Expr) -> Option<&'static str> {
    use Symbol::*;
    Some(match &expr.kind {
        ExprKind::Integer { .. } => "int",
        ExprKind::Float { .. } => "float",
        ExprKind::String(_) => "string",
        ExprKind::Bool(_) => "bool",
        ExprKind::Unary { operator, operand } => match (operator, default_type(operand)?) {
            (Minus, t @ ("int" | "float")) => t,
            (Bang, "bool") => "bool",
            _ => return None,
        },
        ExprKind::Binary {
            operator,
            left,
            right,
        } => {
            let t = default_type(left)?;
            if t != default_type(right)? {
                return None;
            }
            match (operator, t) {
                (Plus | Minus | Star | Slash, "int" | "float")
                | (Percent, "int")
                | (Plus, "string")
                | (AndAnd | OrOr, "bool") => t,
                (EqualEqual | BangEqual, _)
                | (Less | LessEqual | Greater | GreaterEqual, "int" | "float") => "bool",
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// The first numeric literal too large for its type, with its direct minus sign.
pub(super) fn literal_out_of_range(expr: &Expr) -> Option<Span> {
    match &expr.kind {
        ExprKind::Integer {
            value,
            literal_span,
        } => value.parse::<i32>().is_err().then(|| literal_span.clone()),
        ExprKind::Float {
            value,
            literal_span,
        } => (!value.parse::<f64>().is_ok_and(f64::is_finite)).then(|| literal_span.clone()),
        ExprKind::Unary { operator, operand } => {
            let direct = match &operand.kind {
                ExprKind::Integer {
                    value,
                    literal_span,
                } if *operator == Symbol::Minus && operand.span == *literal_span => {
                    Some(format!("-{value}").parse::<i32>().is_ok())
                }
                ExprKind::Float { literal_span, .. }
                    if *operator == Symbol::Minus && operand.span == *literal_span =>
                {
                    Some(literal_out_of_range(operand).is_none())
                }
                _ => None,
            };
            match direct {
                Some(true) => None,
                Some(false) => Some(expr.span.clone()),
                None => literal_out_of_range(operand),
            }
        }
        ExprKind::Binary { left, right, .. } => {
            literal_out_of_range(left).or_else(|| literal_out_of_range(right))
        }
        _ => None,
    }
}

pub(super) fn range_error(span: Span) -> ParseError {
    ParseError {
        code: "UBI0004".into(),
        message: "Numeric literal is outside its type's range".into(),
        primary: span,
    }
}

fn ident(name: &str, span: &Span) -> Identifier {
    Identifier {
        name: name.into(),
        span: span.clone(),
    }
}
fn name_expr(name: &str, span: &Span) -> Expr {
    Expr {
        span: span.clone(),
        nesting: 1,
        kind: ExprKind::Name(ident(name, span)),
    }
}
impl Parser<'_> {
    pub(super) fn record_bindings(&mut self) -> Result<Vec<Statement>, ParseError> {
        let start = self.advance().span.clone();
        self.expect_symbol(Symbol::LBrace)?;
        let temp = format!("$record{}", start.start);
        let mut fields = vec![];
        let mut names = std::collections::BTreeSet::new();
        loop {
            let field = self.parse_identifier()?;
            let name = if self.eat_symbol(Symbol::Colon).is_some() {
                self.parse_identifier()?
            } else {
                field.clone()
            };
            if !names.insert(name.name.clone()) {
                return Err(self.error_previous("Duplicate record binding"));
            }
            fields.push((field, name));
            if self.eat_symbol(Symbol::Comma).is_none() {
                break;
            }
        }
        self.expect_symbol(Symbol::RBrace)?;
        self.expect_symbol(Symbol::Equal)?;
        let value = self.parse_expression(0)?;
        let end = self.statement_end()?;
        let bind = |span, name, value| Statement {
            span,
            kind: StatementKind::Let {
                name,
                mutable: false,
                annotation: None,
                value,
            },
        };
        let mut out = vec![bind(cover(&start, &end), ident(&temp, &start), value)];
        for (field, name) in fields {
            let span = field.span.clone();
            let member = Expr {
                span: span.clone(),
                nesting: 2,
                kind: ExprKind::Member {
                    object: Box::new(name_expr(&temp, &start)),
                    name: field,
                },
            };
            out.push(bind(span, name, member));
        }
        Ok(out)
    }

    pub(super) fn assign_tuple(&mut self, target: Expr) -> Result<Vec<Statement>, ParseError> {
        let ExprKind::Tuple(items) = target.kind else {
            unreachable!()
        };
        let mut names = std::collections::BTreeSet::new();
        let mut bindings = Vec::new();
        let mut updates = Vec::new();
        for item in items {
            let ExprKind::Name(id) = &item.kind else {
                return Err(self.error_previous("Expected variable in tuple assignment"));
            };
            if !names.insert(id.name.clone()) {
                return Err(self.error_previous("Duplicate tuple assignment target"));
            }
            let temp = format!("$swap{}", item.span.start);
            bindings.push(Pattern {
                span: id.span.clone(),
                kind: PatternKind::Binding(ident(&temp, &id.span)),
            });
            updates.push(Statement {
                span: item.span.clone(),
                kind: StatementKind::Assign {
                    value: name_expr(&temp, &id.span),
                    target: item,
                },
            });
        }
        let rhs = self.parse_expression(0)?;
        let end = self.statement_end()?;
        let pattern = Pattern {
            span: target.span.clone(),
            kind: PatternKind::Tuple(bindings),
        };
        updates.insert(
            0,
            Statement {
                span: cover(&target.span, &end),
                kind: StatementKind::LetPattern {
                    pattern,
                    annotation: None,
                    value: rhs,
                },
            },
        );
        Ok(updates)
    }

    pub(super) fn coalesce(&mut self, subject: Expr) -> Result<Expr, ParseError> {
        let some = self.advance().span.clone();
        let none = self.advance().span.clone();
        let fallback = self.parse_expression(0)?;
        let span = cover(&subject.span, &fallback.span);
        let nesting = self.nested_depth([subject.nesting, fallback.nesting].into_iter(), &span)?;
        let binding = Pattern {
            span: some.clone(),
            kind: PatternKind::Binding(ident("$present", &some)),
        };
        let arms = vec![
            MatchArm {
                span: some.clone(),
                guard: None,
                body: name_expr("$present", &some),
                pattern: Pattern {
                    span: some,
                    kind: PatternKind::Some(Box::new(binding)),
                },
            },
            MatchArm {
                span: cover(&none, &fallback.span),
                guard: None,
                body: fallback,
                pattern: Pattern {
                    span: none,
                    kind: PatternKind::None,
                },
            },
        ];
        Ok(Expr {
            span,
            nesting,
            kind: ExprKind::Match {
                subject: Box::new(subject),
                arms,
            },
        })
    }

    pub(super) fn comprehension(&mut self, start: Span) -> Result<Expr, ParseError> {
        let at = self.expect_keyword("for")?.span;
        let param = self.arrow_parameter()?;
        self.expect_keyword("in")?;
        // The next top-level => separates the comprehension body.
        let mut items = self.parse_expression_with_comparison(0, &mut false, false)?;
        let predicate = if let Some(token) = self.eat_keyword("if") {
            Some((
                token.span,
                self.parse_expression_with_comparison(0, &mut false, false)?,
            ))
        } else {
            None
        };
        self.expect_symbol(Symbol::FatArrow)?;
        let body = self.parse_expression(0)?;
        let end = self.expect_symbol(Symbol::RBracket)?.span;
        let apply = |op: &str,
                     token: &Span,
                     list: Expr,
                     body: Expr,
                     span: Span|
         -> Result<Expr, ParseError> {
            let arrow = Expr {
                span: cover(token, &body.span),
                nesting: self.nested_depth([body.nesting].into_iter(), token)?,
                kind: ExprKind::Arrow {
                    parameters: vec![param.clone()],
                    body: Box::new(body),
                },
            };
            Ok(Expr {
                nesting: self.nested_depth([list.nesting, arrow.nesting].into_iter(), &span)?,
                span,
                kind: ExprKind::Call {
                    callee: Box::new(name_expr(op, token)),
                    arguments: vec![list, arrow],
                    labels: vec![],
                },
            })
        };
        if let Some((guard, condition)) = predicate {
            let span = cover(&start, &condition.span);
            items = apply("filter", &guard, items, condition, span)?;
        }
        apply("map", &at, items, body, cover(&start, &end))
    }

    pub(super) fn newline(&self) -> bool {
        self.source[self.previous().span.end..self.current().span.start].contains(['\n', '\r'])
    }
    pub(super) fn statement_end(&mut self) -> Result<Span, ParseError> {
        if let Some(token) = self.eat_symbol(Symbol::Semicolon) {
            return Ok(token.span);
        }
        if !self.at_symbol(Symbol::RBrace) && !self.at_eof() && !self.newline() {
            return Err(self.error("Expected a semicolon or line break"));
        }
        self.breaks.push(self.current().span.start);
        Ok(self.previous().span.clone())
    }
    pub(super) fn word(&self, word: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Identifier(s) if s == word)
    }
    pub(super) fn prefix_argument(&self) -> bool {
        let next = &self.tokens[self.position + 1];
        match &next.kind {
            TokenKind::Identifier(_)
            | TokenKind::Integer(_)
            | TokenKind::Float(_)
            | TokenKind::String(_) => true,
            TokenKind::Keyword(s) => matches!(
                s.as_str(),
                "true" | "false" | "try" | "await" | "match" | "if"
            ),
            TokenKind::Symbol(Symbol::LParen | Symbol::LBracket | Symbol::Minus | Symbol::Bang) => {
                self.current().span.end < next.span.start
            }
            _ => false,
        }
    }
    pub(super) fn header_expression(&mut self, grouped: bool) -> Result<Expr, ParseError> {
        let previous = std::mem::replace(&mut self.header, !grouped);
        let value = self.parse_expression(0)?;
        self.header = previous;
        if grouped {
            self.expect_symbol(Symbol::RParen)?;
        }
        Ok(value)
    }

    pub(super) fn failure(&mut self, start: &Span) -> Result<Expr, ParseError> {
        let error = self.parse_expression(0)?;
        let span = cover(start, &error.span);
        let callee = Expr {
            span: start.clone(),
            nesting: 2,
            kind: ExprKind::Member {
                object: Box::new(name_expr("Result", start)),
                name: ident("Err", start),
            },
        };
        Ok(Expr {
            nesting: self.nested_depth([callee.nesting, error.nesting].into_iter(), &span)?,
            span,
            kind: ExprKind::Call {
                labels: vec![],
                callee: Box::new(callee),
                arguments: vec![error],
            },
        })
    }

    pub(super) fn attempt(&mut self, start: Span) -> Result<Expr, ParseError> {
        let subject = self.parse_expression(13)?;
        let Some(catch) = self.eat_keyword("catch") else {
            return Ok(Expr {
                span: cover(&start, &subject.span),
                nesting: self.nested_depth([subject.nesting].into_iter(), &start)?,
                kind: ExprKind::Propagate(Box::new(subject)),
            });
        };
        let error = self.parse_identifier()?;
        let fallback = self.parse_block()?;
        let span = cover(&start, &fallback.span);
        let nesting = self.nested_depth([subject.nesting, fallback.nesting].into_iter(), &span)?;
        let arm = |tag: &str, binding: Identifier, body: Expr, at: &Span| MatchArm {
            span: cover(at, &body.span),
            guard: None,
            body,
            pattern: Pattern {
                span: at.clone(),
                kind: PatternKind::Variant {
                    qualifier: ident("Result", at),
                    name: ident(tag, at),
                    called: true,
                    payloads: vec![Pattern {
                        span: binding.span.clone(),
                        kind: PatternKind::Binding(binding),
                    }],
                },
            },
        };
        // '$' is outside the source identifier alphabet.
        let ok = arm("Ok", ident("$ok", &start), name_expr("$ok", &start), &start);
        let err = arm(
            "Err",
            error,
            Expr {
                span: fallback.span.clone(),
                nesting: fallback.nesting,
                kind: ExprKind::Block(fallback),
            },
            &catch.span,
        );
        Ok(Expr {
            span,
            nesting,
            kind: ExprKind::Match {
                subject: Box::new(subject),
                arms: vec![ok, err],
            },
        })
    }

    pub(super) fn interpolate(&mut self) -> Result<Expr, ParseError> {
        let prefix = self.advance().span.clone();
        let string = self.advance().span.clone();
        let mut result = Expr {
            span: prefix.clone(),
            nesting: 1,
            kind: ExprKind::String(String::new()),
        };

        let mut cursor = string.start + 1;
        let end = string.end - 1;
        let mut segment = cursor;
        // Scan original UTF-8 so diagnostics point at the exact field even after escapes.
        while cursor < end {
            let rest = &self.source[cursor..end];
            if rest.starts_with("\\u{") {
                cursor += rest.find('}').unwrap() + 1;
            } else if rest.starts_with('\\') || rest.starts_with("{{") || rest.starts_with("}}") {
                cursor += 2;
            } else if rest.starts_with('}') {
                return Err(self.error_previous("Unmatched closing brace in interpolation"));
            } else if rest.starts_with('{') {
                let Some(close) = crate::lexer::interpolation_end(rest, 0).map(|end| end - 1)
                else {
                    return Err(self.error_previous("Unclosed interpolation"));
                };
                let path = &rest[1..close];
                let span = |start, end| Span {
                    source_id: string.source_id.clone(),
                    start,
                    end,
                };
                if cursor > segment {
                    result = self.append_string(
                        result,
                        &self.source[segment..cursor],
                        span(segment, cursor),
                    )?;
                }
                let field = if path.starts_with('(') && path.ends_with(')') {
                    let mut inner = lex(&string.source_id, path).map_err(from_lex_error)?;
                    for token in &mut inner.tokens {
                        token.span.start += cursor + 1;
                        token.span.end += cursor + 1;
                    }
                    if inner.tokens.len() > MAX_TOKENS || !inner.comments.is_empty() {
                        return Err(self.error_previous("Invalid interpolation expression"));
                    }
                    let mut parser = Parser {
                        source: self.source,
                        breaks: vec![],
                        type_brackets: vec![],
                        negations: vec![],
                        header: false,
                        tokens: inner.tokens,
                        comments: vec![],
                        position: 0,
                        depth: self.depth,
                    };
                    let expr = parser.parse_expression(0)?;
                    if !parser.at_eof() {
                        return Err(parser.error("Expected a single expression"));
                    }
                    expr
                } else {
                    let mut offset = cursor + 1;
                    let mut field: Option<Expr> = None;
                    for part in path.split('.') {
                        if !part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                            || !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                            || part == "_"
                            || crate::KEYWORDS.contains(&part)
                        {
                            return Err(self.error_previous(
                                "Interpolation requires a name or field path. Put any other expression in parentheses",
                            ));
                        }
                        let at = span(offset, offset + part.len());
                        field = Some(if let Some(object) = field {
                            Expr {
                                span: cover(&object.span, &at),
                                nesting: self.nested_depth([object.nesting].into_iter(), &at)?,
                                kind: ExprKind::Member {
                                    object: Box::new(object),
                                    name: ident(part, &at),
                                },
                            }
                        } else {
                            name_expr(part, &at)
                        });
                        offset += part.len() + 1;
                    }
                    field.unwrap()
                };
                let call = Expr {
                    span: span(cursor, cursor + close + 1),
                    nesting: self.nested_depth([field.nesting].into_iter(), &string)?,
                    kind: ExprKind::Call {
                        labels: vec![],
                        callee: Box::new(name_expr("toString", &span(cursor, cursor + 1))),
                        arguments: vec![field],
                    },
                };
                result = self.concat(result, call)?;
                cursor += close + 1;
                segment = cursor;
            } else {
                cursor += rest.chars().next().unwrap().len_utf8();
            }
        }
        if segment < end {
            result = self.append_string(
                result,
                &self.source[segment..end],
                Span {
                    start: segment,
                    end,
                    ..string.clone()
                },
            )?;
        }
        result.span = cover(&prefix, &string);
        Ok(result)
    }
    fn append_string(&self, left: Expr, raw: &str, span: Span) -> Result<Expr, ParseError> {
        let decoded = lex(
            &span.source_id,
            &format!("\"{}\"", raw.replace("{{", "{").replace("}}", "}")),
        )
        .map_err(from_lex_error)?;
        let TokenKind::String(value) = &decoded.tokens[0].kind else {
            unreachable!()
        };
        self.concat(
            left,
            Expr {
                span,
                nesting: 1,
                kind: ExprKind::String(value.clone()),
            },
        )
    }
    fn concat(&self, left: Expr, right: Expr) -> Result<Expr, ParseError> {
        let span = cover(&left.span, &right.span);
        Ok(Expr {
            nesting: self.nested_depth([left.nesting, right.nesting].into_iter(), &span)?,
            span,
            kind: ExprKind::Binary {
                left: Box::new(left),
                operator: Symbol::Plus,
                right: Box::new(right),
            },
        })
    }
}

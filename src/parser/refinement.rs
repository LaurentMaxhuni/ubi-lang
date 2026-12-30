use super::sugar::{literal_out_of_range, range_error};
use super::{Expr, ExprKind, ParseError, Symbol};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bounds {
    pub min: i32,
    pub max: i32,
}

impl Bounds {
    pub(super) fn parse(expr: &Expr, string: bool) -> Result<Self, ParseError> {
        let mut bounds = Self {
            min: if string { 0 } else { i32::MIN },
            max: i32::MAX,
        };
        let subject = if string { "length(value)" } else { "value" };
        let mut pending = vec![expr];
        while let Some(term) = pending.pop() {
            let error = |message: String| ParseError {
                code: "UBI0020".into(),
                message,
                primary: term.span.clone(),
            };
            let invalid = || {
                error(format!(
                    "Expected a comparison between {subject} and an integer literal"
                ))
            };
            let ExprKind::Binary {
                left,
                operator,
                right,
            } = &term.kind
            else {
                return Err(invalid());
            };
            if *operator == Symbol::AndAnd {
                pending.extend([left.as_ref(), right.as_ref()]);
                continue;
            }
            let (limit, reversed) = if is_subject(left, string) {
                (integer(right), false)
            } else if is_subject(right, string) {
                (integer(left), true)
            } else {
                return Err(invalid());
            };
            if let Some(span) = literal_out_of_range(if reversed { left } else { right }) {
                return Err(range_error(span));
            }
            let n = limit.ok_or_else(invalid)?;
            let empty = || error("Refinement has no valid values".into());
            match (operator, reversed) {
                (Symbol::LessEqual, false) | (Symbol::GreaterEqual, true) => {
                    bounds.max = bounds.max.min(n)
                }
                (Symbol::GreaterEqual, false) | (Symbol::LessEqual, true) => {
                    bounds.min = bounds.min.max(n)
                }
                (Symbol::Less, false) | (Symbol::Greater, true) => {
                    bounds.max = bounds.max.min(n.checked_sub(1).ok_or_else(empty)?)
                }
                (Symbol::Greater, false) | (Symbol::Less, true) => {
                    bounds.min = bounds.min.max(n.checked_add(1).ok_or_else(empty)?)
                }
                _ => return Err(invalid()),
            }
            if bounds.min > bounds.max {
                return Err(empty());
            }
        }
        Ok(bounds)
    }

    pub(crate) fn literal(self, expr: &Expr) -> Option<bool> {
        let n = match &expr.kind {
            ExprKind::String(s) => i32::try_from(s.chars().count()).ok()?,
            _ => integer(expr)?,
        };
        Some((self.min..=self.max).contains(&n))
    }
}

fn is_subject(expr: &Expr, string: bool) -> bool {
    if !string {
        return matches!(&expr.kind, ExprKind::Name(n) if n.name == "value");
    }
    matches!(&expr.kind, ExprKind::Call { callee, arguments, labels }
        if labels.is_empty() && matches!(&callee.kind, ExprKind::Name(n) if n.name == "length")
        && arguments.len() == 1 && is_subject(&arguments[0], false))
}

fn integer(expr: &Expr) -> Option<i32> {
    match &expr.kind {
        ExprKind::Integer { value, .. } => value.parse().ok(),
        ExprKind::Unary {
            operator: Symbol::Minus,
            operand,
        } => match &operand.kind {
            ExprKind::Integer { value, .. } => format!("-{value}").parse().ok(),
            _ => None,
        },
        _ => None,
    }
}

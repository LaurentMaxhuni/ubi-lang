// Fuse a pure integer filter followed by addition, or its conditional loop form.
// Only one sign can pass the predicate, so a final range check detects every
// possible intermediate overflow. Mixed signs must keep ordered checked_add.
use super::*;

fn local(e: &ExprIr) -> Option<&str> {
    if let E::Local(name) = &e.kind {
        Some(name)
    } else {
        None
    }
}

fn addition(e: &ExprIr, acc: &str, item: &str) -> bool {
    matches!(&e.kind, E::Binary { operator: Symbol::Plus, left, right }
        if e.ty == ValueType::Int && local(left) == Some(acc) && local(right) == Some(item))
}

fn predicate(e: &ExprIr, item: &str) -> Option<String> {
    let E::Binary {
        operator,
        left,
        right,
    } = &e.kind
    else {
        return None;
    };
    let E::Integer(n) = right.kind else {
        return None;
    };
    if local(left)? != item || n == i32::MIN {
        return None;
    }
    let op = match operator {
        Symbol::Greater if n >= -1 => ">",
        Symbol::GreaterEqual if n >= 0 => ">=",
        Symbol::Less if n <= 1 => "<",
        Symbol::LessEqual if n <= 0 => "<=",
        Symbol::EqualEqual => "==",
        _ => return None,
    };
    Some(format!("x {op} {n}i32"))
}

fn builtin<'a>(e: &'a ExprIr, expected: &str) -> Option<&'a [ExprIr]> {
    let E::Builtin { name, arguments } = &e.kind else {
        return None;
    };
    (name == expected).then_some(arguments)
}

struct Sum<'a> {
    source: &'a str,
    condition: String,
    seed: i32,
}

fn pipeline<'a>(block: &'a BlockIr, tail: &'a ExprIr) -> Option<Sum<'a>> {
    let [list, init, callback] = builtin(tail, "fold")? else {
        return None;
    };
    let E::Integer(seed) = init.kind else {
        return None;
    };
    let E::Arrow {
        parameters, body, ..
    } = &callback.kind
    else {
        return None;
    };
    let [acc, item] = parameters.as_slice() else {
        return None;
    };
    if !addition(body, &acc.name, &item.name) {
        return None;
    }
    let filter = match block.statements.as_slice() {
        [] => list,
        [stmt] => match &stmt.kind {
            S::Let { name, value, .. } if local(list)? == name => value,
            _ => return None,
        },
        _ => return None,
    };
    let [input, test] = builtin(filter, "filter")? else {
        return None;
    };
    let E::Arrow {
        parameters, body, ..
    } = &test.kind
    else {
        return None;
    };
    let [param] = parameters.as_slice() else {
        return None;
    };
    Some(Sum {
        source: local(input)?,
        condition: predicate(body, &param.name)?,
        seed,
    })
}

fn single_statement(block: &BlockIr) -> Option<&S> {
    let [stmt] = block.statements.as_slice() else {
        return None;
    };
    block.tail.is_none().then_some(&stmt.kind)
}

// Prove every intermediate fits i32 using conservative absolute bounds.
fn bounded_int(e: &ExprIr, bounds: &[(&str, i32)]) -> Option<(i32, String)> {
    match &e.kind {
        E::Integer(n) => Some((n.checked_abs()?, format!("{n}i32"))),
        E::Local(n) => Some((bounds.iter().find(|(s, _)| s == n)?.1, local_name(n))),
        E::Binary {
            left,
            operator,
            right,
        } => {
            let (a, x) = bounded_int(left, bounds)?;
            let (b, y) = bounded_int(right, bounds)?;
            let (bound, op) = match operator {
                Symbol::Plus => (a.checked_add(b)?, "+"),
                Symbol::Minus => (a.checked_add(b)?, "-"),
                Symbol::Star => (a.checked_mul(b)?, "*"),
                _ => return None,
            };
            Some((bound, format!("({x} {op} {y})")))
        }
        _ => None,
    }
}

// A positive constant remainder re-establishes the accumulator bound on
// every iteration. Keep ordered checks for large seeds.
pub(super) fn bounded_loop(
    item: &str,
    range: &ExprIr,
    body: &BlockIr,
    fallback: &str,
) -> Option<String> {
    let [lo, hi] = builtin(range, "range")? else {
        return None;
    };
    let (E::Integer(start), E::Integer(end)) = (&lo.kind, &hi.kind) else {
        return None;
    };
    let S::Assign { name, value } = single_statement(body)? else {
        return None;
    };
    let E::Binary {
        left,
        operator: Symbol::Percent,
        right,
    } = &value.kind
    else {
        return None;
    };
    let E::Integer(m) = right.kind else {
        return None;
    };
    if m <= 0 || start >= end || item == name {
        return None;
    }
    let bounds = [
        (item, start.checked_abs()?.max((end - 1).checked_abs()?)),
        (name.as_str(), m - 1),
    ];
    let (_, dividend) = bounded_int(left, &bounds)?;
    let acc = local_name(name);
    let i = local_name(item);
    Some(format!(
        r#"if {acc}.unsigned_abs() < {m} {{
        for {i} in {start}i32..{end}i32 {{ {acc} = {dividend} % {m}i32; }}
    }} else {{ {fallback} }}"#
    ))
}

// A private map built in one loop and observed only through a point query
// has no observable insertion order. Keep the public ordered ABI unchanged.
pub(super) fn local_index(block: &BlockIr) -> Option<String> {
    let [init, iteration] = block.statements.as_slice() else {
        return None;
    };
    let S::Let {
        name: map,
        value,
        mutable: true,
    } = &init.kind
    else {
        return None;
    };
    builtin(value, "mapEmpty")?;
    let S::For {
        name,
        iterable,
        body,
    } = &iteration.kind
    else {
        return None;
    };
    let S::Assign { name: dest, value } = single_statement(body)? else {
        return None;
    };
    let [base, k, v] = builtin(value, "mapSet")? else {
        return None;
    };
    let E::Builtin {
        name: op,
        arguments,
    } = &block.tail.as_deref()?.kind
    else {
        return None;
    };
    let [target, query] = arguments.as_slice() else {
        return None;
    };
    if dest != map
        || local(base)? != map
        || local(target)? != map
        || (local(k)? != name && local(v)? != name)
        || !matches!(iterable.ty, ValueType::List(_))
        || k.ty != ValueType::Int
        || v.ty != ValueType::Int
    {
        return None;
    }
    let key = local_name(local(k)?);
    let val = local_name(local(v)?);
    let xs = local_name(local(iterable)?);
    let item = local_name(name);
    let needle = local_name(local(query)?);
    let result = match op.as_str() {
        "mapGet" => format!("index.get(&{needle}).copied()"),
        "mapHas" => format!("index.contains_key(&{needle})"),
        _ => return None,
    };
    // Only local reads and scalar writes, so nothing here can fault.
    Some(format!(
        r#"{{
        let mut index=std::collections::HashMap::with_capacity({xs}.len());
        for &{item} in &{xs} {{index.insert({key},{val});}}
        {result}
    }}"#
    ))
}

fn conditional_loop<'a>(block: &'a BlockIr, tail: &ExprIr) -> Option<Sum<'a>> {
    let [init, iteration] = block.statements.as_slice() else {
        return None;
    };
    let S::Let {
        name: acc,
        value,
        mutable: true,
    } = &init.kind
    else {
        return None;
    };
    let E::Integer(seed) = value.kind else {
        return None;
    };
    let S::For {
        name,
        iterable,
        body,
    } = &iteration.kind
    else {
        return None;
    };
    let branch = match (&body.tail, body.statements.as_slice()) {
        (Some(branch), []) => branch.as_ref(),
        (None, [stmt]) => match &stmt.kind {
            S::Expression(branch) => branch,
            _ => return None,
        },
        _ => return None,
    };
    let E::If {
        condition,
        then_branch,
        else_branch,
    } = &branch.kind
    else {
        return None;
    };
    let S::Assign { name: dest, value } = single_statement(then_branch)? else {
        return None;
    };
    if !matches!(iterable.ty, ValueType::List(_))
        || dest != acc
        || local(tail)? != acc
        || !matches!(else_branch.kind, E::Unit)
        || !addition(value, acc, name)
    {
        return None;
    }
    Some(Sum {
        source: local(iterable)?,
        condition: predicate(condition, name)?,
        seed,
    })
}

fn recognize(block: &BlockIr) -> Option<Sum<'_>> {
    let tail = block.tail.as_deref()?;
    pipeline(block, tail).or_else(|| conditional_loop(block, tail))
}

pub(super) fn can_inline(block: &BlockIr) -> bool {
    recognize(block).is_some()
}

pub(super) fn optimize(block: &BlockIr, fallback: String) -> String {
    let Some(sum) = recognize(block) else {
        return fallback;
    };
    let Sum {
        source,
        condition,
        seed,
    } = sum;
    if seed == i32::MIN {
        return fallback;
    }
    let input = local_name(source);
    // Up to u32::MAX i32 values cannot overflow the i64 accumulator. Fall back
    // near the call limit, where the callbacks would fault.
    format!(
        r#"{{
        if depth + 1 < MAX_CALLS && u32::try_from({input}.len()).is_ok() {{
            fn accepts(x:i32) -> bool {{ {condition} }}
            #[inline(always)]
            fn reduce(xs:&[i32]) -> i64 {{
                xs.iter().map(|&x| if accepts(x) {{ i64::from(x) }} else {{ 0 }}).sum()
            }}
            {}
            let total = dispatch(&{input});
            i32::try_from(total + i64::from({seed}i32)).map_err(|_| OVERFLOW)?
        }} else {fallback}
    }}"#,
        include_str!("reduce.rs.in")
    )
}

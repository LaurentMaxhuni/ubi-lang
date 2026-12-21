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
    // Fixed, per input and per selected element, matching the ordinary lowering.
    ticks: (u32, u32, u32),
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
    let (filter, fixed) = match block.statements.as_slice() {
        [] => (list, 6),
        [stmt] => match &stmt.kind {
            S::Let { name, value, .. } if local(list)? == name => (value, 8),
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
        ticks: (fixed, 5, 5),
    })
}

fn single_statement(block: &BlockIr) -> Option<&S> {
    let [stmt] = block.statements.as_slice() else {
        return None;
    };
    block.tail.is_none().then_some(&stmt.kind)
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
    // Only local reads and scalar writes. Nothing else can fault before LIMIT.
    // Init and loop setup cost two each, the query three, each write six.
    Some(format!(
        r#"{{
        if steps.get() < 7 || {xs}.len() > ((steps.get()-7)/6) as usize {{return Err(LIMIT);}}
        steps.set(steps.get()-7-6*{xs}.len() as u32);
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
    let (branch, each) = match (&body.tail, body.statements.as_slice()) {
        (Some(branch), []) => (branch.as_ref(), 6),
        (None, [stmt]) => match &stmt.kind {
            S::Expression(branch) => (branch, 7),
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
        ticks: (5, each, 3),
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
        ticks: (fixed, each, selected),
    } = sum;
    if seed == i32::MIN {
        return fallback;
    }
    let input = local_name(source);
    // At most 100k i32 values fit this budget. A wider accumulator cannot
    // overflow. Fall back near either limit to preserve the first fault.
    format!(
        r#"{{
        if depth < 31 && steps.get() >= {fixed} && {input}.len() <= (steps.get() - {fixed}) as usize / 10 {{
            fn accepts(x:i32) -> bool {{ {condition} }}
            #[inline(always)]
            fn reduce(xs:&[i32]) -> (i64,u32) {{
                xs.iter().fold((0,0), |(sum,n),&x| {{
                    let keep = accepts(x);
                    (sum + if keep {{ i64::from(x) }} else {{ 0 }}, n + u32::from(keep))
                }})
            }}
            {}
            let (total, count) = dispatch(&{input});
            steps.set(steps.get() - {fixed} - {each} * {input}.len() as u32 - {selected} * count);
            i32::try_from(total + i64::from({seed}i32)).map_err(|_| OVERFLOW)?
        }} else {fallback}
    }}"#,
        include_str!("reduce.rs.in")
    )
}

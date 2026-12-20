use super::*;

fn call(source: &str, tokens: &[Span], cursor: usize) -> Option<(usize, usize)> {
    let mut stack = vec![];
    for (i, t) in tokens
        .iter()
        .enumerate()
        .take_while(|(_, t)| t.start < cursor)
    {
        match &source[t.start..t.end] {
            "(" | "[" | "{" => stack.push((i, 0)),
            ")" | "]" | "}" => {
                stack.pop()?;
            }
            "," => {
                if let Some((_, arg)) = stack.last_mut() {
                    *arg += 1;
                }
            }
            _ => {}
        }
    }
    stack
        .into_iter()
        .rev()
        .find(|(i, _)| *i > 0 && &source[tokens[*i].start..tokens[*i].end] == "(")
}

pub(super) fn help(
    source: &str,
    tokens: &[Span],
    cursor: usize,
    symbols: &BTreeMap<&str, Symbol<'_>>,
) -> Option<Value> {
    let (open, index) = call(source, tokens, cursor)?;
    let name = &tokens[open - 1];
    let s = symbols.get(&source[name.start..name.end])?;
    if s.kind != 3 {
        return None;
    }
    let text = &s.text[s.start..];
    let spans = editor_tokens(text);
    let mut params = Vec::new();
    let mut level = 0;
    let mut start = 0;
    for t in &spans {
        let word = &text[t.start..t.end];
        if level == 0 && word != "(" {
            continue;
        }
        if level == 1 && matches!(word, "," | ")") {
            let label = text[start..t.start].trim();
            if !label.is_empty() {
                params.push(json!({"label":label}));
            }
            if word == ")" {
                return Some(
                    json!({"signatures":[{"label":&text[..t.end],"parameters":params}],
                    "activeSignature":0,"activeParameter":index.min(params.len().saturating_sub(1))}),
                );
            }
            start = t.end;
        }
        match word {
            "(" | "<" | "[" | "{" => {
                if level == 0 {
                    start = t.end;
                }
                level += 1;
            }
            ")" | ">" | "]" | "}" => level -= 1,
            _ => {}
        }
    }
    None
}

#[test]
fn nested_argument_index() {
    let text = "send(map([1,2], f), 3";
    assert_eq!(call(text, &editor_tokens(text), text.len()), Some((1, 1)));
}

//! Point the import specifiers of packaged browser scripts at packaged modules.
//!
//! This is a token scanner, not a JavaScript parser. It knows enough to tell an
//! import specifier from strings, comments, templates and regular expressions.

const DEV: &[u8] = b"/__ubi/modules/";
/// Starter hosts import this path whatever the packaged entry is called.
const DEFAULT_ENTRY: &[u8] = b"/__ubi/modules/src/main.mjs";

#[derive(Clone, Copy, PartialEq)]
enum Token<'a> {
    Start,
    Word(&'a [u8]),
    /// A literal or a closed expression. A following slash divides.
    Value,
    Punct(u8),
    Spread,
    /// A closed block or control-flow head. A following slash starts a regex.
    Closed,
}

#[derive(Clone, Copy)]
enum Open {
    /// Whether a slash after the closing bracket divides.
    Bracket(bool),
    Template,
}

/// `modules` is the relative URL of the modules directory from this script.
/// `entry` replaces the default entry path when the project has no such module.
pub(crate) fn rewrite(source: &[u8], modules: &str, entry: Option<&str>) -> Vec<u8> {
    let mut output = Vec::with_capacity(source.len());
    let mut copied = 0;
    for start in specifiers(source) {
        let quote = source[start - 1];
        let rest = &source[start..];
        if !rest.starts_with(DEV) {
            continue;
        }
        // The path ends before any query, fragment or template substitution.
        let end = rest
            .iter()
            .position(|b| *b == quote || matches!(b, b'?' | b'#' | b'$'))
            .unwrap_or(rest.len());
        output.extend_from_slice(&source[copied..start]);
        output.extend_from_slice(modules.as_bytes());
        copied = start + DEV.len();
        if let (Some(entry), true) = (entry, &rest[..end] == DEFAULT_ENTRY) {
            output.extend_from_slice(entry.as_bytes());
            copied = start + end;
        }
    }
    output.extend_from_slice(&source[copied..]);
    output
}

/// Offsets just past the opening quote of every static or dynamic specifier.
fn specifiers(source: &[u8]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut before = Token::Start;
    let mut last = Token::Start;
    // Inside an import or export clause, where `from "x"` names a module.
    let mut clause = false;
    // Windows editors often add a byte order mark, which browsers strip.
    let mut at = if source.starts_with(b"\xEF\xBB\xBF") {
        3
    } else {
        0
    };
    if source[at..].starts_with(b"#!") {
        at = line_end(source, at);
    }
    while let Some(&byte) = source.get(at) {
        let next = source.get(at + 1).copied();
        let start = at;
        let token = match byte {
            b if b.is_ascii_whitespace() => {
                at += 1;
                continue;
            }
            b'/' if next == Some(b'/') => {
                at = line_end(source, at);
                continue;
            }
            b'/' if next == Some(b'*') => {
                at = find(source, at + 2, b"*/").map_or(source.len(), |end| end + 2);
                continue;
            }
            b'/' if !divides(before, last) => {
                at = regex_end(source, at);
                Token::Value
            }
            b'"' | b'\'' | b'`' => {
                let static_import = byte != b'`'
                    && (last == Token::Word(b"import") || clause && last == Token::Word(b"from"));
                let dynamic_import = last == Token::Punct(b'(') && before == Token::Word(b"import");
                if static_import || dynamic_import {
                    found.push(at + 1);
                }
                if static_import {
                    clause = false;
                }
                if byte == b'`' {
                    template(source, at + 1, &mut at, &mut open)
                } else {
                    at = string_end(source, at);
                    Token::Value
                }
            }
            b if is_word(b) => {
                let number = b.is_ascii_digit();
                while source
                    .get(at)
                    .is_some_and(|b| is_word(*b) || number && *b == b'.')
                {
                    at += 1;
                }
                let word = &source[start..at];
                if number || matches!(last, Token::Punct(b'.' | b'#')) {
                    // Members such as `loader.import` are ordinary names.
                    Token::Value
                } else {
                    if matches!(word, b"import" | b"export") {
                        clause = true;
                    }
                    Token::Word(word)
                }
            }
            b'.' if source[at..].starts_with(b"...") => {
                at += 3;
                Token::Spread
            }
            b'(' => {
                at += 1;
                let control = matches!(last, Token::Word(b"if" | b"while" | b"for" | b"with"));
                open.push(Open::Bracket(!control));
                Token::Punct(byte)
            }
            b'[' | b'{' => {
                at += 1;
                open.push(Open::Bracket(byte == b'[' || opens_object(last)));
                Token::Punct(byte)
            }
            b')' | b']' | b'}' => match open.pop() {
                Some(Open::Template) => template(source, at + 1, &mut at, &mut open),
                Some(Open::Bracket(false)) => {
                    at += 1;
                    Token::Closed
                }
                _ => {
                    at += 1;
                    Token::Value
                }
            },
            _ => {
                at += 1;
                Token::Punct(byte)
            }
        };
        if matches!(token, Token::Punct(b) if !matches!(b, b'{' | b',' | b'*')) {
            clause = false;
        }
        before = last;
        last = token;
    }
    found
}

/// Scan template text up to its closing backtick or next substitution.
fn template<'a>(source: &[u8], from: usize, at: &mut usize, open: &mut Vec<Open>) -> Token<'a> {
    let mut index = from;
    while let Some(&byte) = source.get(index) {
        match byte {
            b'\\' => index += 2,
            b'`' => {
                *at = index + 1;
                return Token::Value;
            }
            b'$' if source.get(index + 1) == Some(&b'{') => {
                open.push(Open::Template);
                *at = index + 2;
                return Token::Punct(b'{');
            }
            _ => index += 1,
        }
    }
    *at = source.len();
    Token::Value
}

fn divides(before: Token, last: Token) -> bool {
    match last {
        Token::Value => true,
        Token::Word(word) => !is_operator_word(word),
        // `count++ / 2`
        Token::Punct(sign @ (b'+' | b'-')) => before == Token::Punct(sign),
        _ => false,
    }
}

/// Whether `{` after this token starts an object literal instead of a block.
fn opens_object(last: Token) -> bool {
    match last {
        Token::Word(word) => is_operator_word(word) && !matches!(word, b"else" | b"do"),
        Token::Punct(byte) => !matches!(byte, b';' | b'{' | b'>'),
        Token::Spread => true,
        _ => false,
    }
}

fn is_operator_word(word: &[u8]) -> bool {
    matches!(
        word,
        b"return"
            | b"typeof"
            | b"instanceof"
            | b"in"
            | b"of"
            | b"new"
            | b"delete"
            | b"void"
            | b"throw"
            | b"case"
            | b"do"
            | b"else"
            | b"await"
            | b"yield"
            | b"default"
            | b"extends"
    )
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'\\') || !byte.is_ascii()
}

fn find(source: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    source
        .get(from..)?
        .windows(needle.len())
        .position(|part| part == needle)
        .map(|offset| from + offset)
}

fn line_end(source: &[u8], from: usize) -> usize {
    source[from..]
        .iter()
        .position(|byte| matches!(byte, b'\n' | b'\r'))
        .map_or(source.len(), |offset| from + offset)
}

/// Strings and regexes stop at a line break, so one misread cannot spread.
fn string_end(source: &[u8], from: usize) -> usize {
    let quote = source[from];
    let mut at = from + 1;
    while let Some(&byte) = source.get(at) {
        match byte {
            b'\\' if source[at + 1..].starts_with(b"\r\n") => at += 3,
            b'\\' => at += 2,
            b'\n' | b'\r' => return at,
            _ if byte == quote => return at + 1,
            _ => at += 1,
        }
    }
    source.len()
}

fn regex_end(source: &[u8], from: usize) -> usize {
    let mut at = from + 1;
    let mut class = false;
    while let Some(&byte) = source.get(at) {
        match byte {
            b'\\' => at += 1,
            b'\n' | b'\r' => return at,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => {
                at += 1;
                while source.get(at).is_some_and(|byte| is_word(*byte)) {
                    at += 1;
                }
                return at;
            }
            _ => {}
        }
        at += 1;
    }
    source.len()
}

#[cfg(test)]
mod tests {
    use super::rewrite;

    fn run(source: &str) -> String {
        String::from_utf8(rewrite(source.as_bytes(), "./modules/", None)).unwrap()
    }

    #[test]
    fn rewrites_every_specifier_form() {
        for source in [
            "import '/__ubi/modules/a.mjs';",
            "\u{feff}import '/__ubi/modules/a.mjs';",
            "\u{feff}import { a } from '/__ubi/modules/a.mjs';",
            "import{a}from\"/__ubi/modules/a.mjs\"",
            "import * as a from '/__ubi/modules/a.mjs';",
            "import from, { from as b, \"x y\" as c } from\n  '/__ubi/modules/a.mjs';",
            "export * from '/__ubi/modules/a.mjs';",
            "export * as ns from '/__ubi/modules/a.mjs';",
            "export { a } /* from 'x' */ from '/__ubi/modules/a.mjs';",
            "await import(/* lazy */ '/__ubi/modules/a.mjs?v=1#x');",
            "import(`/__ubi/modules/${name}.mjs`);",
            "import('/__ubi/modules/' + name);",
            "[...import('/__ubi/modules/a.mjs')]",
            "const t = `${await import('/__ubi/modules/a.mjs')}`;",
            "if (x) /[/'\"`]/.test(y); import('/__ubi/modules/a.mjs');",
            "const n = a++ / 2; import('/__ubi/modules/a.mjs'); b / 1;",
            "const n = (a) / 2, s = '/'; import('/__ubi/modules/a.mjs');",
            "function f() {}\n/`/.test(x); import('/__ubi/modules/a.mjs');",
            "const n = {}.x / 2; const q = `a${{b: `}`}.b}c`; import('/__ubi/modules/a.mjs');",
            "// it's\r\nimport '/__ubi/modules/a.mjs';",
        ] {
            assert_eq!(
                run(source),
                source.replace("/__ubi/modules/", "./modules/"),
                "{source}"
            );
        }
    }

    #[test]
    fn leaves_everything_that_is_not_a_specifier() {
        for source in [
            "console.log('/__ubi/modules/a.mjs');",
            "// import '/__ubi/modules/a.mjs'",
            "/* import('/__ubi/modules/a.mjs') */",
            "const s = \"import '/__ubi/modules/a.mjs'\";",
            "const s = `import('/__ubi/modules/a.mjs')`;",
            "const r = /import('\\/__ubi/;",
            "loader.import('/__ubi/modules/a.mjs');",
            "Array.from('/__ubi/modules/a.mjs');",
            "export const from = '/__ubi/modules/a.mjs';",
            "import { a } from './a.js'; log('/__ubi/modules/a.mjs');",
            "import './__ubi/modules/a.mjs';",
            "import '/__ubi/status';",
            "import '\\",
            "`${",
        ] {
            assert_eq!(run(source), source, "{source}");
        }
    }

    #[test]
    fn resolves_the_entry_before_a_url_suffix() {
        for suffix in ["?v=1", "#x", "?v=1#x", "${query}"] {
            let import = |path: &str| format!("import(`{path}{suffix}`)");
            assert_eq!(
                rewrite(
                    import("/__ubi/modules/src/main.mjs").as_bytes(),
                    "./modules/",
                    Some("app.mjs")
                ),
                import("./modules/app.mjs").as_bytes()
            );
        }
        let other = b"import '/__ubi/modules/src/main.mjs.map'";
        assert_eq!(
            rewrite(other, "./modules/", Some("app.mjs")),
            b"import './modules/src/main.mjs.map'"
        );
    }

    #[test]
    fn uses_the_packaged_entry_and_keeps_other_bytes() {
        let source = b"\xff\nimport '/__ubi/modules/src/main.mjs';";
        assert_eq!(
            rewrite(source, "../modules/", Some("app.mjs")),
            b"\xff\nimport '../modules/app.mjs';"
        );
        assert_eq!(
            rewrite(source, "../modules/", None),
            b"\xff\nimport '../modules/src/main.mjs';"
        );
    }
}

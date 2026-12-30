//! Independent SPEC section 22 token, comment, and idempotence expectations.
use crate::formatter::format_source;
use crate::lexer::lex;

fn spellings(source: &str) -> Vec<String> {
    let lexed = lex("main.ubi", source).unwrap();
    let mut spans: Vec<_> = lexed
        .tokens
        .iter()
        .map(|t| &t.span)
        .chain(lexed.comments.iter().map(|c| &c.span))
        .collect();
    spans.sort_by_key(|s| s.start);
    spans
        .into_iter()
        .filter(|s| s.start != s.end)
        .map(|s| source[s.start..s.end].to_owned())
        .collect()
}

#[test]
fn format_preserves_spelling_comments_order_and_is_idempotent() {
    for source in [
        "// header😀\nexport fn main( )-> int{/*before*/let n=0010; // value\n n+2/*tail*/}\n// end\n",
        "export fn text()->string{\"a\\u{1F600}\\n\\\"\"}// trailing\n",
        "record Box<T>{value:T} fn id<T>(x:T)->T{x} export fn main()->int{let b:Box<int> =Box{value:id(2)};b.value}",
        "export async fn main()->int{let n=await value();n} async fn value()->int{1}",
        "export fn main()->int{let mut n=0;while(n<3){n=n+1;}n}",
        "record Callbacks{value:List<fn(int,)->fn()->int>} fn make(n:int)->fn(int)->fn()->int{(x:int)=>()=>n+x}",
    ] {
        let formatted=format_source(source).unwrap();
        assert_eq!(spellings(source),spellings(&formatted));
        assert_eq!(format_source(&formatted).unwrap(),formatted);
        assert!(formatted.ends_with('\n'));
    }
}

#[test]
fn invalid_syntax_has_no_formatted_result() {
    for source in [
        "export fn main( {",
        "export fn main() -> string { \"unfinished",
        "export fn main() -> int { 1 + }",
    ] {
        assert!(
            format_source(source).is_err(),
            "invalid source formatted: {source}"
        );
    }
}

#[test]
fn type_brackets_are_tight_and_comparisons_keep_their_spaces() {
    let source = "record Pair < A, B > { first: A, second: Map < string, List < B > > }
enum Tree < T > { leaf(T), node(List < Tree < T > >) }
fn id < T: Eq > (x: T) -> T { x }
fn pick(f: fn(List < int >) -> Option < int >, pair: Option < (int, string) >) -> List < fn(int) -> int > { [] }
export fn main() -> bool { let xs: List < int > = [1,2]; let a = 1; let b = 2; a<b && (a>(b)) && [a<b,b>a] == [true,false] }
";
    let formatted = format_source(source).unwrap();
    for expected in [
        "record Pair<A, B> {",
        "second: Map<string, List<B>>",
        "enum Tree<T> {",
        "node(List<Tree<T>>)",
        "fn id<T: Eq>(x: T) -> T {",
        "fn pick(f: fn(List<int>) -> Option<int>, pair: Option<(int, string)>) -> List<fn(int) -> int> {",
        "let xs: List<int> = [1, 2];",
        "a < b && (a > (b)) && [a < b, b > a] == [true, false]",
    ] {
        assert!(formatted.contains(expected), "{expected}\n{formatted}");
    }
    assert_eq!(spellings(source), spellings(&formatted));
    assert_eq!(format_source(&formatted).unwrap(), formatted);
}

#[test]
fn negation_is_tight_and_subtraction_keeps_its_spaces() {
    let source = "export fn main() -> int { let a = - 1; let b = [- a,2 - a]; let c = ! (a == - 1) || ! true; if c { return - a; } let d = 0 - - a; let e = - (a) - (b[0])-1; if a > - 2 { - d } else { (a) - d + e } }";
    let formatted = format_source(source).unwrap();
    for expected in [
        "let a = -1;",
        "let b = [-a, 2 - a];",
        "let c = !(a == -1) || !true;",
        "return -a;",
        "let d = 0 - -a;",
        "let e = -(a) - (b[0]) - 1;",
        "if a > -2 {",
        "    -d",
        "(a) - d + e",
    ] {
        assert!(formatted.contains(expected), "{expected}\n{formatted}");
    }
    assert_eq!(spellings(source), spellings(&formatted));
    assert_eq!(format_source(&formatted).unwrap(), formatted);
}

#[test]
fn lists_are_spaced_after_separators_but_indexes_and_type_comments_stay_put() {
    let source = "fn f(a: int, b: List<int>) -> int { b[a] }
export fn main() -> int { let xs = [[1],[2]]; f(0,[1]) + f(a: 0,b:[2]) + xs[0][0] }
fn note(x: List</* item */int>) -> int { 1 }
";
    let formatted = format_source(source).unwrap();
    for expected in [
        "b[a]",
        "let xs = [[1], [2]];",
        "f(0, [1]) + f(a: 0, b: [2]) + xs[0][0]",
        "/* item */",
    ] {
        assert!(formatted.contains(expected), "{expected}\n{formatted}");
    }
    assert_eq!(spellings(source), spellings(&formatted));
    assert_eq!(format_source(&formatted).unwrap(), formatted);
}

#[test]
fn fallbacks_are_spaced_and_stay_apart_from_propagation() {
    let source = "fn f(a: Option<int>, b: Option<List<int>>) -> Option<int> { let c = a? ?? 1; let d = b??[1]; let e = a??(c); Option.Some(a??-1) }";
    let formatted = format_source(source).unwrap();
    for text in [
        "let c = a? ?? 1;",
        "let d = b ?? [1];",
        "let e = a ?? (c);",
        "Option.Some(a ?? -1)",
    ] {
        assert!(formatted.contains(text), "{text}\n{formatted}");
    }
    assert_eq!(format_source(&formatted).unwrap(), formatted);
}

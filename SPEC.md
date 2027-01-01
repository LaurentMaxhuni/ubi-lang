# Ubi language specification

Version: 0.9 draft, for Ubi 0.5. Release validation is recorded separately from implementation.

## 1. Scope and conformance

Sections 2-7 are the core language: source text, grammar, scope, values, functions, matching, errors and evaluation. They describe the current compiler. Later sections add the library, host access, async code, tools and targets, and give more detail on some core features. Where a dated section says that a core feature is missing or deferred, sections 2-7 win.

A conforming implementation gives the specified values, evaluation order, recoverable errors and fatal faults on every backend. Invalid programs are rejected before anything runs. Optimizations cannot change observable behavior.

The examples in sections 2-7 are tests. `cargo test --test conformance` runs each one on the interpreter, JavaScript, Rust and WebAssembly, and compares the result with the comment above it. `// expect` gives the returned value and `// fault` gives the code of a fatal fault. An example marked `reject` must fail to compile with the code in its label. The larger set in `tests/conformance` works the same way. Expected results come from this specification, never from a backend.

## 2. Source and grammar

### Tokens

Source is UTF-8 without a byte-order mark. Whitespace is tab, line feed, carriage return and space. `//` starts a comment that ends before the next line feed or carriage return. `/* ... */` comments do not nest. An unknown character, or a comment or string that never ends, is a lexical error (`UBI0001`).

Names are ASCII letters, digits and `_`, and do not start with a digit. They are case-sensitive. `_` alone is a pattern, not a name. These words are keywords and cannot be names:

```text
import from export fn record enum let mut return if else match true false
int float bool string unit async await try catch while for in break continue
throw class new null undefined any as
```

The last line is reserved: using one of those words where code is expected reports `UBI0003`. The words `type`, `interface`, `where`, `var`, `fail`, `effects`, `and`, `or` and `not` have a meaning only in the places the grammar shows. Elsewhere they are ordinary names.

Integer literals are decimal digits. Leading zeroes are allowed and do not mean octal. Float literals have digits on both sides of a decimal point, an exponent, or both. A sign is an operator, not part of the literal. There are no hexadecimal literals or digit separators.

```ubi
// expect 10
export fn leadingZeroIsDecimal() -> int { 0010 }
// expect 1500.0
export fn exponentMakesFloat() -> float { 1.5e3 }
// expect 3
export fn commentsDoNotNest() -> int { /* one /* two */ 3 }
```

Strings use double quotes and stay on one line. The escapes are `\"`, `\\`, `\n`, `\r`, `\t` and `\u{...}`, with one to six hexadecimal digits naming a Unicode scalar value. Every other character stands for itself, and no normalization takes place. `f` before a string makes it a template. `{name}` and `{name.field}` insert a value, `{(expression)}` inserts any expression without strings, braces or comments, and `{{` and `}}` are literal braces. Inserted values follow `toString`, so they must be `int`, `bool` or `string`.

```ubi
// expect 2
export fn escapeIsOneScalar() -> int { length("\u{1F4A7}\n") }
// expect "Ada has 3 of {4}"
export fn templateInsertsValues() -> string {
    let name = "Ada";
    let done = 2;
    f"{name} has {(done + 1)} of {{4}}"
}
```

```ubi reject UBI0001
export fn main() -> string { 'single' }
```

```ubi reject UBI0002
export fn main() -> int { 1_000 }
```

```ubi reject UBI0003
export fn main() -> int { null }
```

### Statements and line breaks

A semicolon ends a statement. It can be left out before `}` and where the next token starts on a new line. A line break ends a statement only when the statement cannot continue. A line that starts with `(`, `[`, `.`, `?` or an operator, including `-`, continues the one before it. End the previous statement with `;` when that is not what you mean.

```ubi
// expect 7
export fn operatorContinuesLine() -> int {
    let n = 1
        + 2 * 3
    n
}
// expect -1
export fn semicolonEndsStatement() -> int {
    let n = 1;
    -n
}
```

```ubi reject UBI0002
export fn main() -> int { let a = 1 let b = 2; a + b }
```

### Grammar

`{ x }` means repetition, `[ x ]` optional and `|` alternatives. Quoted text is a token. `NAME`, `INT`, `FLOAT`, `STRING` and `TEMPLATE` are the tokens above. `list(x)` stands for `x, { ",", x }, [ "," ]`: one or more items with an optional final comma. `end` is `;`, or nothing where a semicolon can be left out.

```ebnf
module       = { import }, { declaration } ;
import       = "import", "{", list(NAME), "}", "from", STRING, end ;
declaration  = [ "export" ], ( function | record | refinement | interface | enum ) ;

function     = [ "async" ], "fn", NAME, [ generics ], "(", [ list(parameter) ], ")",
               [ [ "->" ], type ], [ "effects", "(", [ list(NAME) ], ")" ],
               ( block | "=", expression, [ ";" ] ) ;
generics     = "<", list(NAME, [ ":", NAME ]), ">" ;
parameter    = NAME, ":", type, [ "=", expression ] ;
record       = ( "record" | "type" ), NAME, [ generics ], "{", [ list(field) ], "}" ;
interface    = "interface", NAME, [ generics ], "{", list(field), "}" ;
field        = NAME, ":", type ;
refinement   = "type", NAME, "=", ( "int" | "string" ), "where", expression, end ;
enum         = "enum", NAME, [ generics ], "{", list(variant), "}" ;
variant      = NAME, [ "(", list(type), ")" ] ;

type         = "int" | "float" | "bool" | "string" | "unit" | "(", ")"
             | NAME, [ "<", list(type), ">" ]
             | "(", type, ")" | "(", type, ",", [ list(type) ], ")"
             | "fn", "(", [ list(type) ], ")", "->", type ;

block        = "{", { statement }, [ expression ], "}" ;
statement    = "let", [ "mut" ], NAME, [ ":", type ], "=", expression, end
             | "var", NAME, [ ":", type ], "=", expression, end
             | "let", tuple_target, [ ":", type ], "=", expression, end
             | "let", "{", list(NAME, [ ":", NAME ]), "}", "=", expression, end
             | NAME, ( "=" | "+=" | "-=" | "*=" | "/=" ), expression, end
             | "(", list(NAME), ")", "=", expression, end
             | "return", [ expression ], end
             | "fail", expression, end
             | "while", expression, block, [ ";" ]
             | "for", NAME, "in", expression, block, [ ";" ]
             | "for", "(", NAME, "in", expression, ")", block, [ ";" ]
             | ( "break" | "continue" ), end
             | expression, end ;
tuple_target = "(", list(NAME | "_" | tuple_target), ")" ;

expression   = prefix, { binary, prefix } ;          (* see the table below *)
prefix       = ( "-" | "!" | "not" | "await" ), prefix
             | "try", prefix, [ "catch", NAME, block ]
             | postfix ;
postfix      = primary, { "(", [ arguments ], ")" | [ "?" ], ".", NAME
             | "[", expression, "]" | "?" } ;
arguments    = list(expression | NAME, ":", expression) ;  (* named ones last *)
primary      = INT | FLOAT | STRING | TEMPLATE | "true" | "false" | NAME
             | "(", ")" | "(", expression, ")"
             | "(", expression, ",", [ list(expression) ], ")"
             | "[", [ list(expression) ], "]" | comprehension
             | block | if | match | arrow | record_value ;
comprehension = "[", "for", NAME, [ ":", type ], "in", expression,
                [ "if", expression ], "=>", expression, "]" ;
if           = "if", expression, block, [ "else", ( block | if ) ] ;
match        = "match", "(", expression, ")", "{", list(arm), "}" ;
arm          = pattern, [ "if", "(", expression, ")" ], "=>", expression ;
arrow        = ( NAME | "(", [ list(NAME, [ ":", type ]) ], ")" ), "=>", expression ;
record_value = NAME, "{", [ list(value) ], "}"
             | NAME, "{", "...", expression, ",", list(value), "}" ;
value        = NAME, ":", expression ;

pattern      = "_" | NAME | [ "-" ], INT | STRING | "true" | "false"
             | NAME, ".", NAME, [ "(", list(pattern), ")" ]
             | "(", ")" | "(", pattern, ")" | "(", pattern, ",", [ list(pattern) ], ")" ;
```

`fn f() -> int = 1` and `fn f() int { 1 }` are shorter spellings of `fn f() -> int { 1 }`. `var x` means `let mut x`, and `type Name { ... }` means `record Name { ... }`. A tuple with one element needs its comma: `(x,)` is a tuple and `(x)` is `x`. A name followed by `{` starts a record value where that can be told apart from a block. Put parentheses around one in the header of an `if`, `while` or `for`.

### Precedence

Highest first. Operators in one row group from the left, except `??`, which groups from the right.

| Operators | Meaning |
| --- | --- |
| `f(x)` `.` `?.` `[]` `?` | Call, field, optional field, index, propagation |
| `-` `!` `not` `await` `try` | Prefix |
| `*` `/` `%` | |
| `+` `-` | |
| `<` `<=` `>` `>=` | Cannot be chained |
| `==` `!=` | Cannot be chained, also not with an ordering |
| `&&` `and` | |
| `\|\|` `or` | |
| `..` `..=` `??` `\|>` | Range, fallback, pipeline |

`await` binds looser than a call and tighter than `?`, so `await load()?` waits first and then propagates. The two marks of `??` must touch: `a? ?? b` propagates and then falls back.

```ubi
// expect 5
export fn multiplicationFirst() -> int { 11 - 2 * 3 }
// expect 5
export fn subtractionGroupsLeft() -> int { 10 - 3 - 2 }
// expect true
export fn andBeforeOr() -> bool { true or false and false }
// expect false
export fn prefixBeforeComparison() -> bool { !true == true }
// expect 3
export fn sumBeforePipeline() -> int { 2 - 5 |> abs }
// expect 6
export fn sumBeforeRange() -> int { let mut n = 0; for i in 0..3 + 1 { n += i } n }
// expect 9
export fn fallbackGroupsRight() -> int {
    let none: Option<int> = Option.None;
    none ?? none ?? 9
}
```

```ubi reject UBI0002
export fn main() -> bool { 1 < 2 == true }
```

## 3. Names, functions and modules

### Scope

- A name declared by `let` is visible from the end of its statement to the end of its block. Its own initializer still sees the outer name.
- Every block, loop body, `match` arm, arrow and `catch` body has its own scope. An inner scope can reuse a name from an outer one, including a parameter, function or prelude function. Declaring a name twice in one scope is an error (`UBI0011`), and using a name out of scope is `UBI0010`.
- `let` names, parameters, loop names and pattern names cannot be assigned (`UBI0022`). `let mut` and `var` names can be, with a value of the same type. Assignment is a statement. It replaces what the name holds and never changes a value, so fields, list items and other names for the same value stay as they were.
- `let (a, b) = pair` and `let { x, y: height } = point` declare several immutable names after evaluating the right side once.

```ubi
record Point { x: int, y: int }

// expect 5
export fn initializerSeesOuterName() -> int { let n = 2; { let n = n * 2; n } + 1 }
// expect 1
export fn innerScopeEnds() -> int { let n = 1; for n in [5, 6] { let n = n + 1; n; } n }
// expect 4
export fn localHidesFunction() -> int { let length = (n: int) => n + 1; length(3) }
// expect 1
export fn assignmentKeepsOtherNames() -> int {
    let mut p = Point { x: 1, y: 2 };
    let q = p;
    p = Point { ...p, x: 9 };
    q.x
}
// expect 21
export fn swapReadsBothFirst() -> int {
    let mut a = 1;
    let mut b = 2;
    (a, b) = (b, a);
    a * 10 + b
}
```

```ubi reject UBI0011
export fn main() -> int { let n = 1; let n = 2; n }
```

```ubi reject UBI0010
export fn main() -> int { let n = n + 1; n }
```

```ubi reject UBI0022
export fn main() -> int { let n = 1; n = 2; n }
```

```ubi reject UBI0003
record Point { x: int }
export fn main() -> int { let mut p = Point { x: 1 }; p.x = 2; p.x }
```

### Blocks and control flow

- The value of a block is its last expression when no semicolon follows. Otherwise it is `()`. A semicolon discards a value.
- `if` and `while` conditions must be `bool`. The branches of an `if` must have one type. Without `else`, the branch must be `()`.
- `for` goes over a list, the characters of a string, or a range. `a..b` stops before `b` and `a..=b` includes it. `range(a, b)` is `a..b`. A range that starts at or after its end is empty. `a..=b` needs `b + 1` to be an `int`.
- `break` and `continue` act on the innermost loop of the same function. They are not allowed in an arrow inside the loop.
- `return` leaves the innermost function or arrow. Since 0.5, code that a `return`, `break` or `continue` skips is still checked for errors, but it does not affect the function's return type. A branch that always leaves does not take part in the type of its `if` or `match`.

```ubi
// expect 6
export fn blockHasValue() -> int { let n = { let a = 2; a * 3 }; n }
// expect 8
export fn leavingBranchHasNoType() -> int { let n = if false { return 0; } else { 8 }; n }
// expect 9
export fn inclusiveRangeSums() -> int { let mut n = 0; for i in 2..=4 { n += i } n }
// fault UBI-R0001
export fn inclusiveRangeNeedsNextInt() -> int { for i in 1..=2147483647 { return i; } 0 }
// expect 4
export fn loopsStopEarly() -> int {
    let mut n = 0;
    for i in 0..10 {
        if i % 2 == 1 { continue }
        if i == 6 { break }
        n = i
    }
    n
}
```

```ubi reject UBI0020
export fn main() -> int { let n = if true { 1 }; 2 }
```

```ubi reject UBI0020
export fn main() -> int { if 1 { 1 } else { 2 } }
```

```ubi reject UBI0020
export fn main() -> int { for i in 0..3 { let stop = () => { break; }; } 1 }
```

### Functions and calls

- Functions are declared at the top level of a module and can call each other in any order. Parameters have types. Exported, async, generic and recursive functions must state their return type (`UBI0021`). Other functions infer it from every path that returns.
- A trailing parameter can have a default: an expression of number, `bool` and `string` literals and operators. A call passes positional arguments first and can then name the rest. Defaults and named arguments work only when a declared function is called by name. A function used as a value takes all of its arguments (`UBI0023`).
- `x.f(a)` means `f(x, a)`, unless `x` is a record whose field `f` holds a function. `x |> f(a)` always means `f(x, a)`.
- There is no overloading of declared functions, no implicit conversion and no subtyping. Generic parameters are written on the declaration and inferred at each use. Section 17 covers generics, and section 25 covers the `Equatable` bound.
- An arrow is a function value. Its parameter types can be left out where the expected type gives them. It keeps the values that outer names had when it was created, and it cannot assign to those names. Section 23 covers function types.

```ubi
fn scaled(n: int, by: int = 2, plus: int = 0) -> int { n * by + plus }

// expect 7
export fn defaultsAndNames() -> int { scaled(3, plus: 1) }
// expect 13
export fn dotAndPipelineCalls() -> int { 3.scaled(4) |> scaled(1, 1) }
// expect 11
export fn arrowKeepsValue() -> int {
    let mut n = 1;
    let add = (x: int) => x + n;
    n = 100;
    add(10)
}
// expect 12
export fn arrowTypesFromContext() -> int { [1, 2, 3].map(x => x * 2).fold(0, (sum, x) => sum + x) }
```

```ubi reject UBI0021
export fn main() { 1 }
```

```ubi reject UBI0020
export fn main() -> int { let f = x => x + 1; f(1) }
```

```ubi reject UBI0023
fn scaled(n: int, by: int = 2) -> int { n * by }
export fn main() -> int { let f = scaled; f(3) }
```

```ubi reject UBI0022
export fn main() -> int { let mut n = 1; let f = () => { n = 2; }; f(); n }
```

### Modules

- A module has imports and then declarations. Nothing runs when it is loaded. Declarations are private unless marked `export`. Exporting a record or enum also exports its fields or variants. An exported declaration cannot mention a private type (`UBI0013`).
- Functions, records and enums share one set of names per module. They cannot reuse the name of a prelude type or function.
- An import names each declaration it needs from a relative `.ubi` path that starts with `./` or `../`, or from a scoped package (section 29). Paths use `/` and are resolved from the importing file. A path cannot be absolute, leave the project root or contain a backslash. Missing files, missing or private names, and cycles are errors (`UBI0012`). There are no default imports, renamed imports, re-exports or implicit extensions.
- The name of a file is its path from the project root, case-sensitive on every host. Path segments cannot be empty, `.` or `..`, and cannot contain `:` or Unicode control characters. The compiler library reads no files; the CLI supplies them and does not follow paths outside the project root.

```ubi reject UBI0013
record Hidden { n: int }
export fn main() -> Hidden { Hidden { n: 1 } }
```

```ubi reject UBI0011
fn length() -> int { 1 }
export fn main() -> int { 1 }
```

## 4. Values and operators

### Numbers

| Operation | Behavior |
| --- | --- |
| `int` | Signed 32-bit, -2147483648 through 2147483647. A literal outside the range is an error (`UBI0004`). `2147483648` is allowed only directly after `-`, so `-(2147483648)` is an error. |
| `+` `-` `*`, negation | A result outside the range is the fault `UBI-R0001`. Integers never wrap. |
| `int` `/` | Truncates toward zero. Dividing by zero is `UBI-R0002`. The minimum divided by -1 is `UBI-R0001`. |
| `int` `%` | The remainder has the sign of the left operand. Remainder by zero is `UBI-R0002`. The minimum % -1 is 0. |
| `float` | IEEE 754 binary64, rounded to nearest with ties to even after each operation. Operations are not fused or reordered. Runtime results can be infinite, NaN or negative zero. A literal too large for `float` is `UBI0004`, and one too small becomes zero. `%` is not defined for `float`. |
| Float comparison | NaN is not equal to anything, including itself, and every ordering with NaN is false. Both zeroes are equal. |

Both operands of an arithmetic operator or an ordering must be `int`, or both `float`. Convert with `toFloat` and `toInt`. There is no unary `+`.

```ubi
// fault UBI-R0001
export fn additionOverflows() -> int { 2147483647 + 1 }
// expect -2147483648
export fn minimumIsALiteral() -> int { - 2147483648 }
// expect -3
export fn divisionDropsFraction() -> int { -7 / 2 }
// expect -1
export fn remainderFollowsLeft() -> int { -7 % 2 }
// fault UBI-R0002
export fn divisionByZeroFaults() -> int { 1 / 0 }
// expect -Infinity
export fn floatDivisionByZero() -> float { 1.0 / -0.0 }
// expect true
export fn nanDiffers() -> bool { let n = 0.0 / 0.0; n != n && !(n < 1.0) && !(n >= 1.0) }
```

```ubi reject UBI0004
export fn main() -> int { 2147483648 }
```

```ubi reject UBI0020
export fn main() -> float { 1.5 + 1 }
```

### Strings, booleans and equality

- A `string` is an immutable sequence of Unicode scalar values. `length` counts them, and `text[i]` is an `Option<string>` holding one of them. `+` joins two strings. Strings have no ordering.
- `bool` is `true` or `false`. No other value counts as true or false.
- `()` is the only value of type `unit`.
- `==` and `!=` need two operands of the same type and compare by value. Lists and tuples compare their items in order, records compare every field, and enums compare the variant and its payload. Two record types never compare, even with the same fields. A value that holds a NaN is not equal to itself. Functions, capabilities and anything that can hold one cannot be compared. No operation shows whether two values share memory.

```ubi
// expect 3
export fn lengthIsInScalars() -> int { length("a💧b") }
// expect "💧"
export fn indexIsInScalars() -> string { "a💧b"[1] ?? "none" }
// expect true
export fn equalityIsByValue() -> bool {
    Point { x: 1, y: 2 } == Point { y: 2, x: 1 } && [(1, "a")] == [(1, "a")]
}
```

```ubi reject UBI0020
export fn main() -> bool { "a" < "b" }
```

```ubi reject UBI0020
export fn main() -> bool { let f = (n: int) => n; f == f }
```

## 5. Immutable aggregates

- `record Name { ... }` declares a new type, different from every other record. `Name { field: value }` gives each field exactly once (`UBI0030`). `Name { ...base, field: value }` copies `base`, which must have the same type, and replaces at least one field.
- `[a, b]` is a `List<T>` whose items have one type. `[]` needs a type from its surroundings. `xs[i]` is an `Option<T>` and is `Option.None` for a negative or too large index. `append` and `set` return new lists.
- `[for x in xs if test => value]` goes over the list `xs`, keeps the items that pass the test and maps them. The test can be left out.
- `(a, b)` is a tuple. Take it apart with `let` or `match`. Section 24 covers tuples.
- `value?.field` reads a field of a record inside an `Option` and gives an `Option`.
- Values can be nested 32 levels deep. Building a deeper one is the fault `UBI-R0005`. A list or string longer than an `int` can count is `UBI-R0003`.
- Changing a list, record or map gives a new value and leaves the old one as it was. That can copy the whole value, which costs time in proportion to its length. An implementation can share unchanged parts or reuse a value nothing else needs, because programs cannot tell. Since 0.6, `items = append(items, x)` and `m = mapSet(m, key, x)` change the value in place when no other value shares it, so filling a list or map in a loop takes linear time. They can copy if `x` or `key` assigns the same variable or contains `await`. `items = set(items, i, x) ?? items` can reuse the list in the same way, but can still take time in proportion to its length when the items are not plain values.

```ubi
// expect "1 9 2"
export fn updateMakesNewRecord() -> string {
    let p = Point { x: 1, y: 2 };
    let q = Point { ...p, y: 9 };
    f"{q.x} {q.y} {p.y}"
}
// expect 0
export fn missingIndexIsNone() -> int { ([1, 2][5] ?? 0) + ([1, 2][-1] ?? 0) }
// expect true
export fn comprehensionFiltersAndMaps() -> bool { [for n in [1, 2, 3] if n != 2 => n * 10] == [10, 30] }
// expect 1
export fn optionalField() -> int { Option.Some(Point { x: 1, y: 2 })?.x ?? 0 }
```

```ubi reject UBI0030
record Point { x: int, y: int }
export fn main() -> int { let p = Point { x: 1 }; p.x }
```

```ubi reject UBI0020
export fn main() -> int { let xs = []; 1 }
```

## 6. Enums, matching and recoverable errors

### Enums and patterns

`enum Name { A, B(int, string) }` declares a new type. Write values as `Name.A` and `Name.B(1, "x")`. The prelude has these two:

```text
enum Option<T> { Some(T), None }
enum Result<T, E> { Ok(T), Err(E) }
```

`match (value) { pattern => result, ... }` evaluates its value once and tries the arms in order. It evaluates only the result of the first arm whose pattern fits and whose `if (...)` guard, when there is one, is true.

- `_` fits anything. A name fits anything and binds it in that arm. Literal, variant and tuple patterns fit equal values, and can be nested. There are no patterns for float literals, records or lists; bind those to a name.
- The arms must cover every possible value (`UBI0020`). For `int`, `float`, `string`, records, lists and generic values that takes a `_` or name. An arm with a guard does not count.
- All arms have one type. Every arm is checked, including one that can never be reached. Unreachable arms are allowed.

```ubi
enum Shape { Dot, Box(int, int) }
fn size(shape: Shape) -> int {
    match (shape) {
        Shape.Box(0, _) => 0,
        Shape.Box(w, h) if (w == h) => w * w,
        Shape.Box(w, h) => w * h,
        Shape.Dot => 1
    }
}

// expect "0 9 6 1"
export fn firstFittingArmRuns() -> string {
    let sizes = [Shape.Box(0, 5), Shape.Box(3, 3), Shape.Box(2, 3), Shape.Dot].map(size);
    join(sizes.map(n => toString(n)), " ")
}
// expect "second"
export fn nestedTuplePattern() -> string {
    match ((Option.Some(2), true)) {
        (Option.None, _) => "first",
        (Option.Some(2), true) => "second",
        _ => "third"
    }
}
```

```ubi reject UBI0020
export fn main() -> int { match (Option.Some(1)) { Option.Some(n) if (n > 0) => n, Option.None => 0 } }
```

```ubi reject UBI0020
export fn main() -> int { match (1) { _ => 1, 2 => "two" } }
```

### Errors

`Option` and `Result` hold outcomes that a caller is expected to handle:

- `value?` and `try value` take the payload of `Some` or `Ok`. On `None` or `Err` they return it from the enclosing function at once. That function must be a declared one, with a stated `Option` return type for an `Option` and a `Result` with exactly the same error type for a `Result` (`UBI0033`). They cannot be used in an arrow. When the surrounding code expects a type `T` in a function that returns an `Option`, the operand is checked against `Option<T>`, so `let task: Task = jsonDecode(text)?` works (0.6 development).
- `fail error` returns `Result.Err(error)`.
- `try value catch e { ... }` takes the payload of `Ok`, or runs the block with the error in `e`. It works in any function.
- `value ?? fallback` takes the payload of `Some`, or evaluates the fallback.

```ubi
fn digit(text: string) -> Result<int, string> {
    if length(text) != 1 { fail "length" }
    match (parseInt(text)) { Option.Some(n) => Result.Ok(n), Option.None => Result.Err("digit") }
}
fn digitSum(a: string, b: string) -> Result<int, string> { Result.Ok(digit(a)? + try digit(b)) }
fn firstPlusOne(xs: List<int>) -> Option<int> { Option.Some(xs[0]? + 1) }

// expect 5
export fn propagationTakesPayload() -> int { try digitSum("2", "3") catch e { 0 } }
// expect "length"
export fn firstErrorIsReturned() -> string { match (digitSum("", "x")) { Result.Err(e) => e, _ => "ok" } }
// expect 7
export fn optionPropagates() -> int { (firstPlusOne([]) ?? 5) + (firstPlusOne([1]) ?? 0) }
```

```ubi reject UBI0033
export fn main() -> int { parseInt("1")? }
```

```ubi reject UBI0020
export fn main() -> int { 1 ?? 2 }
```

## 7. Evaluation order and fatal faults

### Order

Everything is evaluated once, from left to right:

- An operator evaluates its left operand, then its right one. `&&` skips the right one when the left is false, `||` when the left is true, and `??` when the left is `Some`.
- A call evaluates the function, then its arguments. Arguments run in the order of the parameters, also when they are named. For `x.f(a)` and `x |> f(a)`, `x` runs first.
- List items, tuple items and record fields run in written order. A record update evaluates its base first.
- `name = value` evaluates the value and then assigns. `name += value` reads the name first.
- `if` and `match` evaluate only the chosen branch or arm. A guard runs only after its pattern fits. `for` evaluates what it loops over once, before the first turn.
- A `return`, `break`, `continue`, propagated error or fault stops the rest of the expression. What ran before it stays done.

```ubi
fn pair(a: int, b: int) -> int { a * 10 + b }

// expect 16
export fn operandsReadInOrder() -> int { let mut n = 1; n + { n = 10; 5 } + n }
// expect 12
export fn namedArgumentsFollowParameters() -> int { let mut n = 1; pair(b: { n = 2; n }, a: n) }
// expect 6
export fn compoundAssignmentReadsFirst() -> int { let mut n = 1; n += { n = 10; 5 }; n }
// expect 3
export fn skippedSideNeverRuns() -> int { if false && 1 / 0 == 0 { 0 } else { Option.Some(3) ?? 1 / 0 } }
// fault UBI-R0001
export fn firstFaultWins() -> int { (2147483647 + 1) + 1 / 0 }
```

### Faults

A fatal fault ends the running call from the host. Nothing in Ubi can catch it, and `try ... catch` does not either. Output and other effects that already happened are not undone. Hosts get a stable code and a message, separate from `Result` values. The CLI prints them to stderr and exits with a nonzero code. Text from a host exception is not part of this contract.

| Code | Cause |
| --- | --- |
| `UBI-R0001` | Integer overflow |
| `UBI-R0002` | Integer division or remainder by zero |
| `UBI-R0003` | A length that does not fit `int`, or `clamp` with its bounds reversed |
| `UBI-R0004` | A host adapter broke its contract |
| `UBI-R0005` | A limit below, nesting over 32 levels, or no memory left |

```ubi
// fault UBI-R0002
export fn catchDoesNotStopFaults() -> int { try digit(toString(1 / 0)) catch e { 5 } }
```

### Limits

The compiler accepts files up to 1 MiB with up to 500,000 tokens, and 32 levels of nesting. A project has up to 1,024 modules and 16 MiB of source. Going over reports `UBI0090`.

Execution limits depend on the host:

| Host | Nested calls | Work limit |
| --- | --- | --- |
| `ubi run`, `ubi test`, `ubi ui`, packaged desktop apps | 1,000 | none |
| JavaScript and compiled Rust/Wasm output | 1,000 | none |
| Compiled Android and iOS output | 250 | none |
| `ubi serve` and packaged servers | 1,000 | 100,000,000 steps per handler or middleware call; `--max-steps N` changes it |
| Website playground | 32 | 1,000,000 steps |

Each active named function or closure counts as one nested call, including the exported entry function. A host with a work limit counts one step for each evaluated source expression, executed source statement, visited collection item and function entry. Limits apply to each exported invocation separately. Exceeding one ends that invocation with fatal `UBI-R0005` and a message that names the active limit: `Too many nested calls (limit N)` or `Work limit reached (N steps)`. A JavaScript engine that runs out of stack earlier reports the nested-call fault. Without a work limit, an infinite loop runs until its host stops it.

## 8. Host boundary and unsupported operations

Ordinary Ubi code has no ambient `window`, `document`, `process`, console, filesystem, network, clock, randomness, or arbitrary JavaScript import. Named `.ubi` imports resolve only Ubi modules. Unsupported host access is rejected before execution. Trusted JavaScript hosts validate inbound arguments recursively: numeric kind/range, booleans, Unicode strings, record fields, enum tags/payloads, and lists. Wrong/missing/extra record fields, sparse lists, malformed tags, lone surrogates, cycles, functions, getters/proxies, and unexpected host objects are invalid data; never run getters to decode input. Adapters decode serialized input or known adapter-owned data instead of inspecting arbitrary live host objects; they cannot promise to detect a malicious JavaScript proxy safely. Copy accepted data into immutable Ubi values. Adapters must distinguish int and float using the declared type, since a JavaScript number alone carries no Ubi type.

Adapters must return a typed decoding error for malformed foreign results and normalize documented recoverable exceptions into the declared Result error. Unexpected exceptions or contract violations cause `UBI-R0004`. Reject malformed inbound invocation arguments before executing Ubi code; that is a host validation failure, not a Ubi value. Trusted adapters implement the boundary and can violate it; effects do not isolate malicious JavaScript dependencies.

The permission contract requires host-created opaque capability values and finite effects on named functions, checked transitively through calls and recursion. Ordinary Ubi cannot construct capabilities; an effectful operation needs both its matching scoped capability and a declared effect. Pure functions/arrows cannot call effectful functions indirectly through aliases or imported names. Capability scope controls authority; effects describe possible operations. Section 20 defines synchronous adapters and effects, and section 21 asynchronous ones. There is no JavaScript fallback for anything this specification leaves out.

## 9. Diagnostics and edits

Versioned JSON diagnostic envelope (a check with no diagnostics still emits this envelope with an empty array):

```json
{
  "schemaVersion": 1,
  "offsetUnit": "utf8-byte",
  "sources": [{ "id": "main.ubi", "revision": "sha256:<64 lowercase hex digits>" }],
  "diagnostics": [{
    "code": "UBI0010",
    "severity": "error",
    "message": "Unknown name: missing",
    "primary": { "sourceId": "main.ubi", "start": 32, "end": 39 },
    "related": [],
    "edits": [{
      "span": { "sourceId": "main.ubi", "start": 32, "end": 39 },
      "sourceRevision": "sha256:<64 lowercase hex digits>",
      "replacement": "existing",
      "applicability": "maybe-incorrect"
    }]
  }]
}
```

Required diagnostic fields: code, severity (`error`, `warning`, `note`), nonempty human message, primary span, related spans. `related` entries have `{ "span": <span>, "message": <nonempty text> }`. `edits` is optional; absence means no suggestion. Sources include every supplied module, sorted by source ID; each revision is SHA-256 of exact original bytes, including line endings. Primary and related spans refer to these IDs. All spans are zero-based, half-open UTF-8 byte offsets `[start, end)`, with `0 <= start <= end <= byteLength`; empty spans mark insertion points/EOF. Never use UTF-16 indices. Valid-text spans end on scalar boundaries; malformed-encoding diagnostics may point at invalid bytes.

Sort diagnostics by source ID, primary start, primary end, code, then message (strings use lexicographic UTF-8 byte order; offsets use numeric order). Sources use the same string ordering. Codes/severity/spans are normative; wording may improve without changing the schema. An error prevents building/executing any module in that graph; warnings/notes do not. Check/build exit zero on success and nonzero on errors. JSON diagnostics go to stdout with no human text mixed in; human diagnostics go to stderr. Artifact placement and operational CLI exit-code categories are specified in Milestone 1.

An edit's `sourceRevision` must match both the envelope source revision and current file bytes. Apply a diagnostic's edits atomically after checking all sources/revisions/ranges; reject stale edits, overlaps, duplicate insertion points, invalid UTF-8 boundary positions, and replacements containing invalid Unicode scalars without modifying any source. `machine-applicable` means the compiler considers that suggestion safe, not permission to apply it; `maybe-incorrect` requires human review. Related spans and suggestions may be omitted from example expectations, but required diagnostic fields cannot be omitted from emitted output.

| Code | Meaning and required primary span |
| --- | --- |
| `UBI0001` | Invalid token/encoding/escape or unterminated lexical item; offending bytes/token, unterminated item's opening through EOF. |
| `UBI0002` | Invalid grammar or missing token; unexpected token, or zero-width EOF when input ends. |
| `UBI0003` | Unsupported feature; feature keyword/token, or unsupported assignment's entire target (e.g. `task.title`). |
| `UBI0004` | Numeric literal outside representable range; entire literal, including a direct unary negative sign and intervening whitespace/comments when applicable. |
| `UBI0010` | Unknown name; unresolved identifier. |
| `UBI0011` | Duplicate name/declaration/import; second name occurrence. |
| `UBI0012` | Missing/invalid module, missing export, or import cycle; import path token for module/path/cycle errors, imported name for missing export. Cycle reports earliest cycle-edge import by source ID and byte offset, with other edges as related spans. |
| `UBI0013` | Private type exposed by exported signature; offending type name in signature. |
| `UBI0020` | Type mismatch or invalid operator operand; incompatible expression (right operand for differing binary types; operand for unsupported unary use). |
| `UBI0021` | Missing required return annotation; function name. |
| `UBI0022` | Assignment to immutable binding/capture; assignment target name. |
| `UBI0023` | Invalid argument/payload count; entire call/construction. |
| `UBI0030` | Invalid/missing/duplicate record field or invalid field access; unknown/duplicate field name, entire constructor for missing field, accessed field name for invalid access. |
| `UBI0031` | Invalid pattern/variant/payload; offending pattern or constructor. |
| `UBI0032` | Reserved. Non-exhaustive matches use `UBI0020` (section 15). |
| `UBI0033` | Invalid propagation context/error type; `?` token. |
| `UBI0040` | Missing capability/effect or effectful closure; offending call/capture. |
| `UBI0090` | Compiler resource limit exceeded; consuming construct, or zero-width offset 0 if no construct can be decoded. |

Select lexical/unsupported/parse errors before name/type errors for the same offending construct; do not manufacture semantic diagnostics from a failed parse. Unsupported assignment targets are recognized as `UBI0003`, even though not valid statement productions. Otherwise multiple independent errors may be reported. Invalid corpus cases state the required primary error; additional legitimate errors are permitted unless the case explicitly requires an exact list.

## 10. CLI

The package provides these commands (options may appear in either order after the command):

```text
ubi help [command]
ubi <command> --help
ubi check [entry.ubi] [--root <project-dir>] [--target <target>] [--json]
ubi new <directory>
ubi init <directory>
ubi inspect [entry.ubi] [--root <project-dir>] [--target <target>] [--json]
ubi build [entry.ubi] [--root <project-dir>] [--target <target>] [--out-dir <directory>] [--json]
ubi run [entry.ubi] [--root <project-dir>] [--target <target>] [--function <name>] [--args <JSON-array>]
ubi dev [entry.ubi] [--root <project-dir>] [--target web|desktop|mobile|android|ios|cli|server] [--port <0-65535>] [--db <file>] [--native]
```

`--root` defaults to the current working directory. The entry is a canonical root-relative source ID ending in `.ubi`, using `/` separators; absolute paths, empty segments, `.`/`..` segments, backslashes, and Unicode control characters are rejected. The CLI canonicalizes the root and each file it reads. Every resolved file must remain within the canonical root, including after symlink resolution. It loads only the transitive named-import graph reachable from the entry; unrelated files under the root are not inputs. Missing, nonportable, or out-of-root imported files are reported as `UBI0012` at the importing path. Other root/entry/read failures are operational errors.

`help`, `--help` and `-h` print usage to stdout and exit 0 without reading a project. `--help` counts as a request for help only directly after the command (0.6 development).

Without an entry or target, `check`, `inspect` and `fmt` use `main.ubi` when the root has that file and no `ubi.json` (0.6 development).

`check` analyzes the reachable graph and writes diagnostics without creating artifacts. `build` emits one deterministic ESM file for every reachable source: replace that source ID's `.ubi` suffix with `.mjs`, preserve its relative directories under the output directory, and rewrite imports to the corresponding `.mjs` files. Explicit-entry builds default to `<root>/.ubi-build`; config-driven builds use section 13's target directory. A relative `--out-dir` is resolved from the process working directory. Build creates needed directories and writes only its generated `.mjs` files; it does not clean the directory or modify other files there. It refuses an artifact symlink or a parent symlink that would write outside the canonical output directory. `.mjs` makes artifacts directly importable by Node and browsers without package metadata.

`run` builds the same reachable graph into the default build directory, then invokes
an exported entry-module function using `node` from PATH. The function defaults to
`main`; `--function` selects another export. Arguments default to none; `--args`
must be a JSON array of host arguments. Record arguments are JSON strings as in
section 14; top-level JSON null represents unit. These options apply only to
`run`, which rejects `--json` and `--out-dir`. Entry/config/target selection follows
check/build. No source is executed if compilation fails. Node is launched directly
without a shell; source paths, function names, and argument text are data.

Successful invocations exit 0. Unit returns print nothing; string returns print
the string and a newline; other returns print JSON and a newline. JSON output
encodes nested unit as null and float NaN/infinities/negative zero using section 14's
tags. Runtime faults print their stable code/message on stderr and exit 1.
A `main` returning `Result<string, string>` prints
`Ok` text to stdout and exits 0, or prints `Err` text to stderr and exits 2.
Other functions and other Result types keep the JSON output above.
Malformed arguments, missing/non-function exports, host argument validation
failures, missing Node, and other operational errors exit 2 with stderr diagnostics.
Compiler errors retain exit 1 and existing human diagnostic formatting.
A stream attached to a terminal gets a separate layout
that is not a stable format. Pipes, files and `--json` keep the documented text.

The development command accepts one target. Short forms are `--web`, `--desktop`,
`--android`, `--ios`, `--cli` and `--server`. Config mode prefers web then the
first declared target. A directory with main.ubi and no ubi.json defaults to server.
An explicit entry defaults to web. Desktop projects can preview on web and mobile.
Desktop keeps the live model when replacing a pure UI. CLI reruns main on edits.
Server swaps validated routes between requests, keeping the listener and storage.
Only server accepts `--db`. Desktop and CLI reject `--port`.
For Android and iOS, `--native` builds and deploys a development client, using
a free loopback port by default. The host keeps the model and runs pure UI code.
Clients send registered events and display snapshots using native controls.
Updates from a stale code revision cannot dispatch against a new binding.

Browser previews bind IPv4 loopback, port 3000 by default or 0 for a free port.
Android opens the browser through adb reverse and iOS opens the booted simulator.
For UI previews without web/index.html, the embedded renderer requires pure init, view and update.
Initial compilation errors exit 1 and setup errors exit 2. The server prints its
URL and runs until interrupted. It requires no Node.js.

Hosts serve public web assets under `<root>/web` and generated modules.
Import generated modules from `/__ubi/modules/<source-path>.mjs`.
The server supports GET/HEAD, correct MIME types, no-cache responses, 8 KiB
request headers, 200ms socket read/write timeouts, a 500ms total header-read limit,
and an 8 MiB public-asset limit. Oversized headers close the connection without
a response, preserving the bound without writing into an unread request stream.
Accepted connections use blocking I/O with these timeouts, regardless of whether
the host inherits nonblocking mode from the listening socket.
It refuses traversal, hidden paths, out-of-web-root
symlinks, and non-loopback Host headers. It never serves private source/config files or
arbitrary build-directory files. A developer script injected into index.html polls
`/__ubi/status` for revision/error state; errors appear as text in an overlay.

Embedded UI and native preview watchers track imported source contents, including
missing import targets. They compare size and modified time on each check and
contents every five seconds. Every 100 to 350ms between builds, depending on how
long a check takes (350ms in 0.4), custom web hosts check regular
.ubi files and public web assets for metadata
changes, including creations/deletions, and rebuilds the reachable graph when
changes occur. Watch traversal skips symlinks and hidden directories, target, and
node_modules, with a 4096-entry limit. Config changes require restarting dev.
Successful source edits replace the embedded UI against its current model.
Custom hosts can register a synchronous `window.ubiHotReload(nextModule)` hook.
Web assets and hosts without a hook trigger full-page reloads. Failed rebuilds
preserve the running page and return 503 for generated modules until recovery.
Versioned imports use `/__ubi/live/<revision>/<module>` and reject stale revisions.

For web previews (since 0.5), the website exports in section 22
take precedence over host files. The server selects the host once at startup.
It renders each requested page, appends the reload script and watches public
assets even without `web/index.html`. Public `.ubi` samples under `web/` are
UTF-8 plain text in this mode. Unknown addresses return 404. A page evaluation
error returns 500 with escaped text and the reload script for that page.
If a build fails or removes the website export, the overlay reports the error
and the previous routes, runtime and compiled modules remain available together.
The next successful build replaces all three. Mobile previews are unchanged.

Exit status `0` means success, `1` means the reachable graph has compiler errors, and `2` means invalid command/input, root or entry access failure, other source I/O failure, or artifact write failure. The CLI enforces source-byte, project-byte, and module-count budgets before reading additional input; exceeding those filesystem input budgets is an operational error that mentions `UBI0090`, writes to stderr (even with `--json`), and exits `2`. Parser/token/nesting resource diagnostics use the schema-v1 envelope and exit `1`. With `--json`, successful checks/builds and compiler diagnostics use the schema-v1 envelope from section 9 on stdout, with no human text mixed in; a compiler-error result exits `1`. Usage and operational errors are human-readable on stderr (also when `--json` is present) and exit `2`. Without `--json`, diagnostics are written to stderr as `<sourceId>:<start>-<end>: <severity>[<code>]: <message>`.

### Checked module summaries (2026-10-29)

`inspect` loads and checks the same reachable graph as `check`, without executing
source, generating JavaScript, or writing artifacts. Both with and without
`--json`, success writes one JSON object and a newline to stdout. Compiler errors
use the existing diagnostic reporting and exit codes, with no partial summary.
Operational failures retain stderr and exit 2. Config-driven entry/target
selection and filesystem/resource restrictions match `check`.

The summary has `schemaVersion: 1`, `offsetUnit: "utf8-byte"`, and `modules`, sorted
by source ID. Each module contains `id`, its exact-byte `revision`, `imports`
(source order: `names`, literal `path`, resolved `targetId`), and `exports` sorted
by name. Imports are references, not re-exported declarations. Private declarations
and function bodies are omitted. Empty/private-only modules still appear.

Every export has `name`, `kind` (`function`, `record`, `enum`), `documentation`,
`span` (`sourceId`, `start`, `end` for the complete declaration), and
`typeParameters` (source order, each `name` and nullable `bound`). Documentation
is the contiguous block of lexer-recognized `///` line comments immediately
preceding the declaration, with no intervening blank line or code. Strip `///`
and one optional space; join lines with `\n`. Otherwise use an empty string.
Comments inside strings or function bodies cannot document another declaration.

Functions also contain `parameters` (source-order `name`/`type` pairs),
`returnType` (the checked return type), `async` (boolean), and sorted
`effects` (declared capability effects; an empty array means pure).
Records contain source-order `fields` (`name`/`type` pairs). Enums contain
source-order `variants` (`name`, `payloads` as type strings).

Type strings describe checked types: primitive/capability names, `List<T>`, `Option<T>`,
`Result<T, E>`, `HostError`, `Map<K, V>`, `(A, B)` (a singleton has a trailing comma), and
`fn(A, B) -> R`. Generic parameters retain their declared name; nominal types use
`source/id.ubi::Name` followed by `<arguments>` when generic. Nominal references
do not expand fields or variants, so recursive types terminate. Each rendered
type is limited to 65,536 UTF-8 bytes; exceeding this returns `UBI0090` and no
summary. This interface reports compiler facts; no model/provider is consulted.
Existing annotation requirements are unchanged, including explicit return
annotations on exported functions.

### Revision-checked function-body edits (2026-10-29)

The Windows/MSVC `ubi` executable reserves 8 MiB of main-thread stack so the
existing 32-level parser limit can report `UBI0090` instead of exhausting the
platform's smaller default stack. Parsing limits and main-thread UI hosting do
not change. Other build targets retain their platform stack configuration.

```text
ubi edit [entry.ubi] --request <request.json> [--root <project-dir>] [--target <target>] [--apply] [--json]
```

This first structured-edit slice replaces one named top-level function body in
one module of the loaded graph. Functions may be private. The required JSON
request has exactly `schemaVersion: 1`, `sourceId`, `function`, `sourceRevision`,
and `body`. Unknown/duplicate fields, unsupported schema versions, unreachable
source IDs, unknown/non-function names, malformed SHA-256 revision strings,
and stale revisions are rejected. `body` contains a complete brace-delimited
block, with optional leading/trailing whitespace, and no comments or declarations
outside that block. It cannot modify the signature or inject top-level code.
Request files must be regular files, valid UTF-8 JSON, at most 1,048,576 bytes.
Library callers have the same body/source/project limits.

`Compiler::prepare_function_body_edit(&FunctionBodyEdit)` is filesystem-independent:
it returns `PreparedBodyEdit` on success, or `EditError::Request(String)` /
`EditError::Diagnostics { sources, diagnostics }` on failure. The target's syntax
must be parseable to locate the function. Existing type errors may be repaired;
the entire candidate graph must pass the ordinary compiler check. Candidate
diagnostics refer to candidate source bytes/revisions; original syntax failures
refer to original sources. Compiler budgets and effect/capability checks remain
unchanged. Body text is never executed, and no build artifacts are emitted.

`PreparedBodyEdit` serializes as `sourceId`, `function`, `sourceRevision`,
`resultingRevision`, `start`, `end`, `replacement`, and `diff`. The offsets are
half-open UTF-8 byte offsets covering exactly the old block's braces and contents.
`replacement` is the supplied block after trimming its outer whitespace. The
prepared value also exposes `original_source()` / `updated_source()` getters;
those complete source strings are omitted from JSON. Every byte outside the old
block is preserved, including comments, Unicode, line endings and final newline.
Replacement bytes retain their supplied line endings. `diff` is a unified diff
with `a/<sourceId>` / `b/<sourceId>` headers, one hunk, up to three unchanged
context lines at either end and missing-final-newline markers. Identical edits
have an empty diff and unchanged revision.

Preview is the default and never writes source or staging files. `--apply`
explicitly enables saving. Both paths prepare and validate the edit; apply also
rechecks all loaded source revisions and the canonical target path immediately
before replacement. Changed/missing dependencies or changed target identity abort
without saving the proposed edit. Save through a same-directory staged file and
backup, preserving permissions and recovering the original on ordinary failure;
failed recovery must name the retained backup. No-op apply performs no writes.
Targets aliasing another loaded module's canonical file are rejected.
Existing root containment, graph reachability, project selection and resource
limits apply. As with formatting, callers must serialize concurrent writers:
revision comparison and filesystem replacement are not a cross-process
compare-and-swap operation.

With `--json`, success emits `{ "schemaVersion": 1, "applied": <bool>, "edit":
<PreparedBodyEdit> }` and a newline. `applied` is true only for `--apply` (also for
accepted no-ops). Without `--json`, preview prints the diff or `No changes.`,
and apply prints `Applied <sourceId>::<function>` followed by the diff. Compiler
diagnostics follow section 9, exit 1, and never include a success object. Invalid
requests/usage, stale revisions, resource input limits and filesystem failures
write human-readable stderr, including with `--json`, and exit 2. All rejection
paths leave proposed source changes unapplied. No model/provider is involved.

## 11. Review artifacts

`examples/conformance.json` lists public sources, required profiles, entrypoints, typed arguments, and expected values/faults or required compile diagnostics. Float expectations use tagged strings for NaN, infinities, and signed zero so JSON does not lose information; nominal aggregates identify their module/type, enum variant, and payload. The corpus README defines the oracle format. Public `.ubi` fixtures use LF line endings, enforced by `.gitattributes` so checkout conversion cannot invalidate hashes/spans; the compiler still accepts CRLF and counts its exact bytes. `examples/task-list.ubi` declares the intended pure domain interface, with executable example bodies; persistence belongs to later application/host layers.

Human sign-off in `DECISIONS.md` must name the reviewed Git revision and evidence, approve examples and decisions, and explicitly accept Milestone 0's gate. A separate evaluator owns hidden tests outside implementation workspace/credentials. Do not treat public static validation as compiler conformance or claim the hidden evaluation has occurred.

## 12. Windows source-file registration

`scripts/register-windows.ps1` registers `.ubi` as a text source file named
`Ubi source file` for the current Windows user. Opening a source file launches
an editor: detected VS Code by default, otherwise Notepad; `-EditorPath`
selects another executable. Executable and document paths are quoted separately.
Source files are not executed by double-clicking.

Registration uses `HKCU\Software\Classes`, the `Ubi.Source` ProgID, an editor
icon, and an Open With entry. An existing default association or protected
Windows UserChoice is preserved; Windows' Open With UI can select the editor.
Notify the Shell after registration. `-WhatIf` previews without registry writes.
No administrator privileges, compiler installation, or language semantics change
is required.

## 13. Project configuration

An application project declares its shared source entry and intended platforms in
`ubi.json` at its project root:

```json
{
  "schemaVersion": 1,
  "name": "hello-ubi",
  "entry": "src/main.ubi",
  "targets": ["web", "mobile", "desktop", "cli"]
}
```

All four fields are required. The file is strict UTF-8 JSON, limited to 64 KiB;
reject unknown/duplicate fields, unsupported schema versions, blank/control-containing
names, invalid source IDs, and empty/duplicate/unknown targets. Targets are exactly
`web`, `mobile`, `desktop`, and `cli`, with case-sensitive spelling. Entry paths use
section 10's canonical root-relative `.ubi` rules and source containment checks.
The config must be a regular file whose canonical path stays inside the root.

When no explicit entry is supplied, `check`, `build`, `run`, and `dev` load `<root>/ubi.json`.
`dev` selects web by default; other commands follow the selection rules below.
`--target` selects a declared target; a project with one target selects it
automatically. Multiple targets require `--target`; unrecognized or undeclared
selections are operational errors. Explicit entry mode remains compatible and
does not read the config; combining an explicit entry with `--target` is an error.
The project root still defaults to the working directory; no parent search occurs.

Config-driven builds default to `<root>/.ubi-build/<target>/`, preserving module
layout. `--out-dir` overrides this directory with section 10's existing semantics.
Checks create no artifacts. Config/target failures exit 2 on stderr even with
`--json`, before source compilation or artifact creation; successful compilation
and source errors retain the existing diagnostic envelope and exit statuses.

Targets declare application intent and choose output directories. They currently
compile the same shared source to JavaScript ES modules; declaring `mobile` or
`desktop` does not generate packages, launch hosts, grant capabilities, or enable
additional language features. Platform-specific hosts/packagers remain separate
work. The compiler library remains independent of filesystem/project config.

## 14. Record host representation and runtime limits

Exported JavaScript functions accept record arguments as serialized JSON text
containing exactly the declared field names, recursively. They reject live object
arguments without reading their properties, so getters/proxies cannot run during
decoding. Numeric fields use the declared int/float type; float fields additionally
accept the strings `NaN`, `+Infinity`, `-Infinity`, `+0`, and `-0`. Other string
values retain their ordinary string meaning according to their field type.
Unit fields use JSON `null`, decoded to the single Ubi unit value.
Decoded records are copied into frozen field objects. Return records are frozen
field objects, which trusted hosts may serialize before supplying them to another
exported invocation. Internal Ubi calls pass record values directly.
When serializing returned records, hosts must encode unit fields as `null` and
special floats with the tags above; plain JSON serialization otherwise drops
unit fields or loses non-finite float values and the sign of zero.

Record nesting is limited to 32 record levels at runtime. Constructing/updating a
value beyond this limit faults with `UBI-R0005`; inbound arguments exceeding it
are rejected as host validation failures before execution. This bounds recursive
copy/equality/decoding work in both backends without permitting shared mutation.

## 15. Programming foundations (2026-10-03)

Details of lists, `Option`, matching, loops and closures, and the prelude
functions. Sections 2-7 give the rules these build on.

### Types, lists, and Option

`List<T>` and `Option<T>` accept exactly one type argument, including nested
applications and records. No implicit coercion. List literals evaluate elements
left to right and require identical element types; empty literals need an
expected type from an annotation, function result, or call parameter.
The right operand of equality also receives the established left operand type.
`Option.Some(value)` constructs a present value; `Option.None` needs an expected
Option type. Indexing lists and Unicode scalar strings returns Option; negative
or out-of-bounds indices return None. Values and returned aggregates stay
immutable; append/set copy rather than mutate. Recursive host validation uses
serialized JSON for aggregate arguments, as for records; lists encode as arrays,
Options as `{ "tag": "Some", "value": ... }` or `{ "tag": "None" }`. Reject
extra/missing fields, invalid tags, wrong element types, and nesting over 32
aggregate levels. Returned aggregate containers are recursively frozen. Record
limits extend to every aggregate. Equality is structural, with existing NaN
semantics; function values and aggregates containing functions are not equatable.

`match (subject) { pattern => value, ... }` supports bindings, `_`, int/string/bool
literals, and nested `Option.Some(pattern)`/`Option.None` patterns, with optional
`if (bool)` guards. Subject evaluates once; first matching unguarded or true-guard
arm executes. Bindings are immutable and scoped to that arm. All completing arms
have identical types, including statically unreachable arms. Every arm's pattern
and body are typechecked; reachability alone never causes rejection.
Coverage is exhaustive; guarded arms do not establish
coverage. Some coverage requires exhaustive payload coverage. Other types need a
catch-all. The error names up to 10 missing cases, or asks for a `_` case when
the type has no fixed list. Duplicate pattern bindings are rejected. `UBI0020` reports type,
callback, loop-placement, and coverage errors; unresolved names use `UBI0010`.
Immutable assignment, including captured names and loop variables, keeps the
existing `UBI0022` code. `if` statements may omit a separating semicolon.

### Iteration

Statements: `for (name in expression) { ... }`, `while (condition) { ... }`,
`break;`, `continue;`. A trailing semicolon after a loop is optional. Loop bodies
must complete with unit (or transfer control); `while` conditions require bool.
`for` accepts List, string (one scalar string per iteration), and `range(start,
end)`; range uses int endpoints, ascending end-exclusive iteration, and is empty
when start >= end. Range is an opaque iteration value, not a list or exportable
value. It allocates no element buffer. Iterable evaluates once; list/string
iterations use that immutable snapshot. Loop variable is immutable and scoped to
the iteration. Break/continue target the innermost loop and cannot cross a
function/closure boundary. A `while` condition is outside its own loop, so there
they target the enclosing loop. Return inside a loop returns from its function.
Where the host sets a work limit, each condition/iteration consumes a step even
for empty bodies. Each loop body has a fresh lexical scope.
`if (condition) { ... }` without else is permitted as a statement/unit expression;
its completing branch must be unit. An `if` that produces a value needs `else`.

### Closures and collection helpers

`(x: int) => expression` and `(x: int) => { ... }` create pure functions with
inferred return types. Section 23 covers leaving out parameter types and storing
functions. Local inferred function
bindings can be called; named functions can be used as callbacks. Captures are
snapshots at construction, including mutable locals; captured names cannot be
reassigned. Closure-local mutable bindings can be reassigned. Return exits only
the closure.
Callbacks count toward the nested call limit and any work limit in section 7.

Prelude signatures (T/U denote built-in inference, not user generic syntax):

- `length(string | List<T>) -> int`
- `append(List<T>, T) -> List<T>`
- `set(List<T>, int, T) -> Option<List<T>>`
- `map(List<T>, (T) -> U) -> List<U>`
- `filter(List<T>, (T) -> bool) -> List<T>`
- `find(List<T>, (T) -> bool) -> Option<T>`
- `fold(List<T>, U, (U, T) -> U) -> U`

Callbacks execute left to right, once per visited element; find stops at the
first true result. Empty fold returns its initial value. First fault stops all
further work. Callback and argument evaluation precede traversal.

### Strings, math, and conversions

Pure prelude functions, reserved against user declaration/import:

- `contains`, `startsWith`, `endsWith`: `(string, string) -> bool`.
- `trim(string) -> string`: trim ASCII space/tab/CR/LF only.
- `split(string, string) -> List<string>`: literal non-overlapping separator;
  preserve empty fields; empty separator splits scalars (empty text yields []).
- `join(List<string>, string) -> string`.
- `replace(string, string, string) -> string`: replace all non-overlapping matches;
  empty search inserts replacement at scalar boundaries, including both ends.
- `slice(string, int, int) -> string`: scalar indices, clamp to [0,length];
  end-exclusive; return empty when end <= start.
- `abs`, `min`, `max`, `clamp` accept homogeneous int or float operands and return
  that type. clamp requires low <= high, otherwise fatal UBI-R0003. Integer abs
  of minimum int faults UBI-R0001. Float min/max propagate NaN and preserve
  IEEE signed-zero choices; clamp propagates NaN.
- `floor`, `ceil`, `round`, `sqrt`, `sin`, `cos`, `tan`, `log`, `exp`:
  `(float) -> float`; `pow(float, float) -> float`. Round ties away from zero;
  preserve signed zero. Domain errors yield IEEE NaN/infinity. Transcendental
  results may differ in their last bits across hosts; tests use numeric tolerance.
- `toFloat(int) -> float`; `toInt(float) -> Option<int>` truncates toward zero,
  returning None for non-finite/out-of-range truncated values.
  Integer zero results are canonical positive zero at the JavaScript boundary.
- `parseInt(string) -> Option<int>`: full ASCII decimal text with optional +/-;
  no whitespace, separators, radix prefixes, or partial parsing; checked i32.
- `parseFloat(string) -> Option<float>`: full decimal text, optional sign,
  optional decimal point with digits on both sides, optional e/E exponent with
  optional sign and digits. Integer-shaped text is valid; non-finite result is
  None. No whitespace, Infinity/NaN strings, or partial parsing.
- `toString(int | bool | string) -> string`: decimal int, lowercase bool, or
  unchanged string. Float formatting is deferred rather than host-dependent.

Prelude overloads resolve from established argument types; no truthiness,
implicit conversion, ambient host access, or dynamic dispatch is introduced.

## 16. User-defined enums (2026-10-04)

`enum Shape { Point, Rectangle(int, int), Label(string), }` declares at least one
variant. Variant names are unique within their enum. Payloads are positional,
nonempty typed lists; `Point()` in a declaration is invalid. Payload types may
include records, enums (including recursive types), lists, and Options. Forward
references and mutual recursion are allowed, subject to existing aggregate depth
limits. Enum names share the declaration namespace with functions and records.
Export/import and private-signature checks apply as in section 3.

Construct `Shape.Point` or `Shape.Rectangle(3, 4)`. Payload-free variants cannot
be called; payload variants require exactly their declared arguments and types.
Constructors are qualified syntax, not first-class function values. Local names
shadow enum names in expressions; patterns resolve their enum qualifier in the
module type namespace. Wrong enum identity, variant, payload arity, or payload
type is rejected before execution. Constructor arguments evaluate once, left to
right. Construction adds one aggregate level; overflow faults with `UBI-R0005`.
Equality compares nominal identity, variant, then all payloads structurally.

Patterns use `Shape.Point` or `Shape.Rectangle(width, height)`, including nested
enum/Option patterns, literals, bindings, and wildcards. Binding names cannot
repeat within an arm. Coverage must include every possible combination of
payload values, not merely each payload position independently. Guards never
establish coverage. All arms are typechecked, including unreachable arms.
Exhaustiveness checking permits at most 100,000 pattern-matrix work units per
match; each matrix visit, examined row, and examined/copied pattern consumes one
unit. Exceeding this limit reports `UBI0090`, never silently accepts an incomplete
match.
Variant/pattern/type errors use `UBI0020`; constructor argument-count errors use
`UBI0023`; duplicate declarations/variants use `UBI0011`; exported private types
use `UBI0013`. Malformed syntax uses existing parser diagnostics.

JavaScript hosts pass enum arguments as serialized JSON text with exactly
`{ "tag": "Rectangle", "values": [3, 4] }`; payload-free variants have
`"values": []`. Decode only declared tags and exact payload counts/types, applying
the existing recursive float/unit encoding and 32 aggregate-level limit. Live
objects, extra/missing fields, and malformed nested values are rejected before
execution. Returned enums have this same representation; their object, payload
array, and nested containers are frozen. Nominal identity is checked internally;
host JSON acquires the enum type required by the exported parameter.

## 17. Basic generics (2026-10-05)

This slice enables the generic declarations in sections 2-6 for functions,
records, and enums. Parameters are lexical type names, distinct within a
declaration; reject duplicates with `UBI0011` and conflicts with prelude type
names with `UBI0020`. Type applications require exactly the declaration's type
argument count. Without a bound (section 25), values of a type parameter may be passed,
returned, bound, and stored in typed containers; arithmetic, ordering, equality,
and concrete-type operations on an unconstrained parameter are rejected even
when every observed caller uses int. Bodies are checked for all substitutions.
Generic functions require explicit return annotations (`UBI0021`).

Infer invariant arguments from actual function arguments, record fields, enum
payloads, and expected result types. Expected types propagate through annotated
bindings, returns, function tails, branches, and constructor arguments. Multiple
constraints must agree; unresolved parameters and conflicting substitutions use
`UBI0020`. There are no default types or explicit call-site type arguments.
Since 0.5, an argument that cannot supply its own type is checked with
what the other arguments establish, in any order. List helpers given an empty
list take its element type from their item, other list or callback, so
`append([], 1)` is a `List<int>`. Evaluation order does not change.
Empty lists and payload-free variants need enough context to resolve their
types. Generic callbacks may be specialized from an established callback type;
unresolved generic function values are rejected. Types retain nominal source/
declaration identity plus their argument types. `Box<int>` differs from
`Box<string>`; recursive nominal types are permitted subject to existing finite
compiler and runtime limits. Growing instantiation must report `UBI0090` rather
than overflow the compiler stack or hang.

Substitution nesting is capped at 32. During expansion, the combined interned
record/type pool is capped at 4,096 entries plus four per declaration in the
project, up to 65,536. Reachable generic call materialization permits at most
4,096 instances and 32 successive expanding call substitutions. Functions without
type parameters are not instances. Before 0.5 the pool was fixed at 4,096 entries and
ordinary functions counted as instances. Exceeding
these limits uses `UBI0090`; existing parser limits remain independent of runtime
aggregate depth. `effects` is contextual syntax in a function signature and
otherwise remains an ordinary identifier.

Exported generic declarations are available to Ubi imports. Direct host
invocation of a generic function is rejected before execution because a host
has no type-argument channel; use a concrete exported wrapper. Concrete generic
record/enum arguments use the existing exact recursive JSON encoding, validation,
32-level aggregate limit, and immutable returns. Exported generic signatures
must not expose private nominal types, including nested type arguments.
Snapshot closures inside generic functions preserve both captured values and
their concrete instantiated types. Existing evaluation and resource budgets
apply unchanged.

Public JavaScript exports accept exactly their declared host arguments. Generated
Ubi-to-Ubi imports use compiler-reserved `$ubi_internal_*` exports with shared
invocation budgets; these are implementation details outside the host API.
Public wrappers never accept an extra argument to bypass validation or invoke
a generic function. Trusted JavaScript can inspect generated internals; Ubi's
source-level capability/effect checks do not isolate malicious host code.

## 18. Result and propagation (2026-10-05)

The prelude provides nominal `Result<T, E>` with `Ok(T)` and `Err(E)` variants.
Both parameters are inferred invariantly from payloads and expected types;
the missing side requires context. `Result.Ok(3)` alone does not infer E.
Existing nested matching, coverage, equality eligibility, imports, and immutable
payload semantics apply. Prelude names cannot be redeclared or shadowed as types.
Host encoding is the enum envelope: exactly `{ "tag": "Ok", "values": [3] }`
or `{ "tag": "Err", "values": [error] }`, recursively validated and frozen.

A Result operand requires a named function explicitly returning Result with exactly the same E. Evaluate once;
Ok unwraps its payload, Err exits that function preserving the error payload
under the function's result type. U may differ from T. Propagation exits through
loops, blocks, nested arguments, guards, and constructors without evaluating
later operations. It does not exit the caller of that function. Arrows cannot
use `?`, even inside a Result-returning named function. Invalid contexts and mismatched errors use `UBI0033` at the `?` token.

For an `Option<T>` operand, the named function must explicitly return
`Option<U>`. Both `value?` and `try value` evaluate the operand once.
Some yields its payload and None returns None from that function immediately.
The inner types T and U may differ. Optional field access `value?.field`
still maps over an Option without exiting the function. There is no implicit
conversion between Result and Option. Runtime faults still stop execution.

## 19. Immutable maps (2026-10-05)

`Map<K, V>` is an immutable finite insertion-ordered collection with unique keys.
K is int, bool, or string; floats, aggregates, functions, capabilities, and
unconstrained type parameters are invalid key types (`UBI0020`). V follows list
element restrictions. Key equality uses the existing primitive rules, including
Unicode scalar string equality. Map types are invariant.

Prelude operations:

```
mapEmpty() -> Map<K, V>
mapSet(Map<K, V>, K, V) -> Map<K, V>
mapGet(Map<K, V>, K) -> Option<V>
mapHas(Map<K, V>, K) -> bool
mapRemove(Map<K, V>, K) -> Map<K, V>
mapKeys(Map<K, V>) -> List<K>
mapValues(Map<K, V>) -> List<V>
length(Map<K, V>) -> int
```

`mapEmpty` requires an expected Map type. Set replaces an existing value without
moving its key; new keys append. Remove preserves the remaining order; removing
a missing key returns an equal map. Reinserted keys append. Get of a missing key
returns None. Operations never mutate inputs/aliases. Keys/values return fresh
lists in insertion order. Maps are not directly iterable; iterate their keys or
values. Since 0.6, finding a key in a large map takes constant time on average;
earlier versions search from the start. Equality, when V is
equatable, compares key/value associations independent of insertion order.
Evaluate arguments once, left to right. Existing step and 32-level aggregate
budgets apply; map values count as one aggregate level plus their children.

Host Map input uses serialized JSON containing an array of exact two-element
`[key, value]` arrays. Reject duplicate keys, wrong lengths/types, extra envelope
objects, and excess depth before execution. Returned maps use the same entry
array; outer and entry arrays and nested values are frozen. Strings including
`__proto__` and `constructor` are ordinary keys with no object-property meaning.

## 20. Scoped synchronous host access (2026-10-05)

Named functions may declare `effects(console, storage)` after their return type
and before their body. Each name may occur once (`UBI0011`); unknown effects use
`UBI0040`. Omitted/empty effects mean pure. Every called function's declared
effects must be included in the caller's declaration, across imports and
recursion, even when a branch is unreachable. Effectful function values/aliases
and effectful arrows are rejected (`UBI0040`); only direct named calls are allowed.
Pure callbacks remain pure transitively. Shadowed local names resolve normally.

Opaque prelude types `Console` and `Storage` represent authority supplied by a
trusted host. Ordinary Ubi cannot construct them, compare them, put them in
aggregates, return them, pass them through unconstrained generic parameters, or
capture them in arrows. Capability parameters and local aliases passed to named
functions are allowed. A host operation requires both its exact capability
argument and its declared effect; wrong/missing capability and forbidden
capability storage, comparison, return, capture, or generic substitution use
`UBI0040`.
No ambient host access or arbitrary foreign import is introduced.

The prelude adds `HostError { Failure(string), Decode(string) }` and operations:

```
consoleLog(Console, string) -> Result<unit, HostError>       // console
storageGet(Storage, string) -> Result<Option<string>, HostError> // storage
storageSet(Storage, string, string) -> Result<unit, HostError> // storage
storageRemove(Storage, string) -> Result<unit, HostError>    // storage
```

Generated builds requiring capabilities include `.ubi-host.mjs` at their root;
that artifact name is reserved in these builds. Trusted JavaScript imports
`createConsoleCapability(write)` and `createStorageCapability({get,set,remove})`
from that module. Factories snapshot callbacks into an opaque frozen object
registered in a private WeakMap shared by all generated modules in that build.
Capability host arguments must be registered tokens of the correct kind, never
JSON or arbitrary objects. Factories and adapter callbacks are host code and
are not Ubi-callable. Synchronous callbacks receive strings and return serialized
JSON of the operation's exact Result type. Expected failures return
Result.Err(HostError.Failure(message)); malformed responses become
Result.Err(HostError.Decode(message)). Unexpected callback throws produce fatal
`UBI-R0004`. These synchronous callbacks cannot return promises; section 21 covers async ones.
Responses are decoded into immutable typed values before use. Invocation
validation precedes all callbacks. Adapter execution occurs once in source
evaluation order and cannot bypass shared Ubi budgets.

Reference interpretation uses trusted synchronous Rust callbacks with the same
operation contracts and fixed fixtures for independent evaluation. CLI JSON
arguments cannot grant capabilities; examples use an explicit host adapter.
This slice grants no filesystem/network/device access and does not isolate
malicious trusted JavaScript adapters. Async storage, HTTP, and packaging follow
later milestones.

## 21. V1 asynchronous application profile (2026-10-09)

This section supersedes earlier async deferrals. `async fn` declares a named
asynchronous function; its explicit return annotation describes its resolved
value. Every async function requires a return annotation. Hosts receive a
Promise from an exported async function. `await expression` is a prefix
expression and may occur only in an async named function, outside arrows.
Its operand must be a direct call to an async named function or async host
operation. Async calls must be immediately awaited; async function aliases,
callbacks, first-class tasks, detached work, and async arrows are rejected.
These restrictions use `UBI0041`; missing annotations retain `UBI0021`.
Await binds like a prefix operator: `(await operation())?` propagates Result.

Evaluate callee arguments once, left to right, then begin its body immediately.
Await completes before the next source operation; rejection propagates as a
fatal fault. No implicit parallel execution occurs. Synchronous pure functions
remain callable from async functions. Effects propagate through awaited calls
across imports and recursion, including unreachable branches. Existing
capability restrictions and step/frame budgets apply throughout suspension;
concurrent public invocations receive independent budgets. Arrows cannot await
or indirectly invoke async/effectful functions. The AST interpreter executes
the same sequential contracts using deterministic completed host fixtures;
real scheduling is a JavaScript host behavior, tested separately.

Add opaque `Http`, effect `http`, and `HostError.Cancelled(string)`:

```
storageGetAsync(Storage, string) -> Result<Option<string>, HostError>
storageSetAsync(Storage, string, string) -> Result<unit, HostError>
storageRemoveAsync(Storage, string) -> Result<unit, HostError>
httpGet(Http, string) -> Result<string, HostError>
```

These operations require immediate await, the matching capability, and the
matching storage/http effect. Trusted factories in `.ubi-host.mjs` expose
`createAsyncStorageCapability({get,set,remove}, {signal} = {})` and
`createHttpCapability(get, {signal} = {})`. Callbacks receive ordinary operation
arguments followed by an optional AbortSignal and return a Promise of exact
serialized Result JSON. Factories snapshot callbacks. Pre-aborted operations
return Cancelled without invoking adapters. Hosts must honor cancellation;
abort while pending returns Cancelled, releases cancellation listeners, and
cannot resume Ubi execution later. Cancellation cannot undo an already completed
host write. Expected network/storage failures return Failure; malformed JSON
returns Decode; unexpected rejection/throw remains fatal `UBI-R0004`.
HTTP authority is explicitly supplied; trusted adapters enforce allowed URLs,
timeouts, response-size limits, and redirects. No generic JSON cast is added.

## 22. V1 portable application and tooling contract (2026-10-09)

V1 means the same compiled Ubi domain runs in web, Node CLI, and mobile hosts.
Desktop apps use the native UI contract instead (revised 2026-12-24). It does not mean every historical OS/browser version. Support floors and
package tool versions must be explicit in release documentation and lockfiles.
The shared reference app creates, validates, completes, deletes, filters, and
persists tasks; domain rules live in Ubi. Hosts decode persistent data through
concrete exported types, display failures, and preserve existing persisted and
visible data on failed writes or corrupt reads. Web/mobile controls
support keyboard, accessible labels, touch, and narrow screens. Reload and
mobile suspend/resume preserve data through the host storage adapter.

`ubi new <directory>` (alias `ubi init <directory>`) creates a desktop, web and mobile
app without replacing existing files. Both commands use the same starter and
accept exactly one directory, relative to the process working directory or
absolute, optionally followed by `--template app|api|desktop|universal|cli|mobile|library` (section 29). Missing/extra arguments or unsupported options exit 2.
On success they exit 0 and print the created directory plus template-specific next steps.
The default lists `ubi test` and preview commands for desktop, web, Android and iOS.
They do not run those commands, fetch dependencies,
initialize Git or open applications. Existing generator preflight, no-clobber and
symlink protections apply to both aliases; unrelated existing files are preserved.

`ubi package [entry] --target <target>` checks/builds fresh code and
produces a self-contained target directory in `.ubi-dist/<target>` by default;
an output override follows build semantics. Outside the website mode below,
a web project with none of `index.html`,
`app.js`, `style.css` and `storage.js` in `web/` uses the built-in host. It requires
the same pure `init`, `view` and `update` exports as the preview, and includes the
renderer. Other files in `web/` are then left out with a notice on stderr. A project
with only some of the four files is rejected with the missing names. Custom web
packages include public assets and
compiled modules. Web and mobile packaging rewrites `/__ubi/modules/` import
specifiers to relative URLs in every `.js` and `.mjs` web asset. This covers static
imports, re-exports and dynamic imports whose argument starts with a literal. Other
strings, inline HTML scripts and computed specifiers are unchanged. CLI includes its Node host; desktop always writes the
native executable from section 31; mobile includes Capacitor configuration and native
project-generation commands. Native packaging is a separate explicit step,
with precise prerequisites and failure exit codes. Asset paths/symlinks must
remain within the project root; output writes must preserve unrelated files.
Host files and directories whose names start with a dot are skipped with a
notice on stderr, except `.well-known`. Generated configurations never grant remote navigation.

**Web pages (since 0.5).** Before choosing a web host, the CLI
checks the entry for an exported, synchronous, non-generic, effect-free
`site() Site` with resolved result `ubi_modules/@ubi/web/lib.ubi::Site`.
That signature requires an equally pure, synchronous, non-generic export
`view(path: string) List<Element>` whose element resolves to
`ubi_modules/@ubi/web/lib.ubi::Element`. Type identity uses the resolved name.
Other targets and locally declared records keep their previous behavior.

The interpreter calls `site` once per build and `view` separately for each
page. Each call permits 10 million steps, 100,000 returned values, 4 MiB of
string data and 32 aggregate levels (about 14 nested elements around text).
The [web page contract](docs/REFERENCE.md#web-pages) defines address validation,
head order and markup restrictions for both commands. Packaging validates
all destinations before writing complete HTML, compiled modules, optional
`web/` assets and, with an origin, sitemap and robots files. Use a fresh
output directory to exclude obsolete pages. No Node.js process is required.

Since 0.6 development, `--static` omits compiled modules and rejects a page or
script that loads one. `--check-links` rejects repeated IDs and same-page links
without a matching ID. Both require a web page entry and `--target web`.

`ubi fmt [entry] [--root <root>] [--check]` formats reachable source modules;
since 0.4.0 it leaves installed packages in `ubi_modules` unchanged
and writes `List<int>`, `[1, [2]]` and `-x`, where v0.3.0 wrote `List < int >`,
`[1,[2]]` and `- x`;
formatting preserves token spelling, comments, and behavior, and is idempotent.
Check mode writes nothing and returns 1 for noncanonical formatting. Invalid
syntax or operational failure writes no source changes. `ubi --version` reports
the package version. `ubi run` awaits async exports before printing results or
reporting failures. Stable compiler/CLI diagnostics remain available in JSON.

Release evidence distinguishes implemented paths from executed checks. Desktop
requires an actual package and launch on available hosts; mobile requires an
Android emulator/device or iOS build host. Missing SDKs, macOS/Xcode, devices,
signing credentials, and evaluator-owned hidden tests remain explicit unchecked
requirements. No version-1.0 release assertion is made until required checks pass.

## 23. Typed pure function values (2026-10-14)

This section supersedes earlier function-type, function-storage and function-export
deferrals. `fn(T1, T2) -> R` is a structural, synchronous, pure function type.
Zero parameters use `fn() -> R`; a trailing parameter comma is permitted.
Return types are mandatory and bind to the complete following type, allowing
`fn(int) -> fn(int) -> int`. Function types can nest in existing type arguments.
Malformed syntax uses existing parser diagnostics and nesting limits.

Function types may annotate parameters, returns, locals, record fields, and enum
payloads. Functions can be stored in immutable lists, Options, Results, maps
(values only), records and enums, and passed/returned across Ubi modules.
Signatures are invariant: parameter count, parameter types and return type must
match exactly, including nominal identities. There is no subtyping or coercion.
Arrows accept `x => expression`, `(x) => expression` and
`(a, b) => { ... }`. Each omitted parameter type comes from the corresponding
position of the expected function type. For example, `values.map(x => x * 2)`
uses the list element type, and `values.fold("", (s, n) => s + n.toString())`
uses the seed type for `s` and the element type for `n`. Parenthesized
parameters may mix explicit and inferred types. Without context, annotate
the parameters or the binding. Arrows keep inferred results and snapshot captures;
expected types may establish generic named-function instantiations using existing
inference. Unresolved generic function values remain errors. Function-containing
types participate in ordinary generic substitution and existing resource limits.

Without an expected list type, the checker skips leading empty lists and
arrows with omitted parameter types to find the first element that can
provide context. For example, `[[], [1]]` has type `List<List<int>>` and
`[x => x + 1, (x: int) => x * 2]` contains two `fn(int) -> int` values.
All elements must agree. `[[], []]` still needs an annotation. Evaluation
always follows source order.

Only pure synchronous named functions and arrows form function values. Existing
`UBI0040` effect/authority checks and `UBI0041` async restrictions remain in force,
including unreachable branches and indirect calls. Function signatures cannot
contain capabilities, even through nested types or generic substitution; reject
with `UBI0040`. Arrows cannot capture capabilities or acquire effects. Function
types do not add effect annotations, async arrows, tasks or effect polymorphism.

Invoking a function evaluates its callee once, then arguments once left to right.
Returned/captured functions remain valid after the producing frame exits.
Invocation uses the caller's shared step/frame budget, including functions
retrieved from aggregates and imported modules. Captured local bindings stay
immutable snapshots; closure-local reassignment remains allowed. Structural
equality rejects functions and types containing functions, even empty lists or
None values, using existing type-error diagnostics. Map key rules are unchanged.

Ubi `export` permits function-containing types and retains public-type privacy
checks recursively through function signatures. Public host invocation is a
separate boundary: if any declared parameter or return type contains a function,
reject the invocation before evaluating its body, even for empty containers or
unused enum variants. The interpreter returns `InvalidArguments`; JavaScript
public wrappers throw `TypeError` (async wrappers reject). Generic exported
functions retain their existing host restriction. Ubi imports call internal
implementations with shared budgets. No function-valued host input/output,
serialization, unchecked foreign callbacks, or host-provided function authority
is introduced.

## 24. Tuples and destructuring (2026-10-21)

This section supersedes tuple deferrals. Tuples are immutable, ordered,
heterogeneous products. `(T1, T2)` is a structural type and `(e1, e2)` constructs
its value. A singleton requires a comma: `(T,)` and `(e,)`; `(T)` and `(e)` group
one type/expression. A trailing comma is permitted. `()` remains unit, including
in type position. Tuple elements evaluate exactly once, left to right, stopping
on return, propagation or fault. Types match exactly by arity and element types.
Expected types flow into elements, including empty collections and generic
functions. Tuples participate in generic inference/substitution, exported-type
privacy, aggregate storage and existing resource limits.

`let (first, (_, last)) = value;` evaluates its initializer once and introduces
immutable bindings simultaneously after that initializer. Nested tuple patterns,
names and `_` are permitted; an optional type annotation applies to the entire
pattern. Patterns must be irrefutable for the initializer type. `let mut` tuple
destructuring is deferred. Duplicate names in a pattern or the current scope are
errors (`UBI0011`); nested scopes may shadow outer bindings. Refutable patterns,
wrong arity and non-tuple subjects use `UBI0031`. Tuple element assignment and
positional member/index access are deferred; destructuring provides access.

Tuple patterns also appear in `match`, including inside enum payloads, with
ordinary literal/enum subpatterns and guards. Empty `()` patterns match unit.
Exhaustiveness checks whole product combinations, preserving correlations;
guards contribute no coverage. Existing pattern, type and non-exhaustiveness
diagnostics apply. Grouped patterns `(pattern)` are permitted.

Tuple equality compares elements in order and is allowed only if all element
types are equatable; function-containing tuples remain non-equatable even in
empty enclosing containers. Capabilities/ranges cannot be stored in tuples.
Pure functions stored in tuples obey section 23, including recursive public host
rejection before execution and the caller's shared runtime budgets.

The interpreter exposes tuple values as `Value::Tuple` with ordered elements.
JavaScript uses frozen arrays. Public host tuples use serialized JSON arrays of
exactly the declared arity and recursively validated element types; live arrays
are rejected, as for other aggregates. Inputs are copied and frozen, preserving
existing depth/value limits. Unit keeps its existing host
representation. No implicit tuple/list conversion or tuple iteration is added.

## 25. Equality constraints (2026-10-21)

This section supersedes section 17's unbounded-only restriction.
Generic function, record and enum parameters may declare the built-in constraint
`T: Equatable`, for example `fn includes<T: Equatable>(xs: List<T>, x: T) -> bool`.
One optional constraint per parameter is supported, with ordinary trailing-comma
rules. `Equatable` is contextual in constraint position; it is not a value or a
type. Unknown constraint names use `UBI0020` at that name. Malformed syntax keeps
existing parser diagnostics. Unconstrained parameters keep their existing rules.

Equatable guarantees eligibility for existing `==` and `!=`, including inside
aggregates; it does not guarantee reflexivity (NaN remains unequal to itself).
Primitive int, float, bool, string and unit qualify. Lists, Options, maps, tuples,
records and enums qualify only when all component types and all nominal type
arguments qualify, including phantom arguments and unused variants. A parameter
qualifies when it declares Equatable or Comparable. Functions, capabilities and ranges
never qualify, even in empty containers. Recursive nominal types are checked
with finite visited-type traversal and existing compiler bounds.

Bodies are checked universally under their declared constraints. Passing an
unconstrained parameter where Equatable is required is an error even if currently
observed callers use int. Equatable alone does not permit arithmetic, ordering, map
keys of arbitrary type, effectful callbacks, or host authority. Constraint
failure uses `UBI0020` before execution; capability violations retain `UBI0040`.

Every inferred instantiation must satisfy declared constraints: direct/imported
calls, recursive/transitive calls, named-function values specialized from
expected types, record/enum construction and type applications, including
phantom parameters and nested substitutions. An unconstrained generic wrapper
cannot hide a constraint by storing a constrained function in an aggregate or
returning it. All substitutions remain invariant and obey existing depth and
type-pool limits; constraint failures must not be mislabeled resource exhaustion.

Constraints have no runtime representation or dynamic dispatch. Both execution
paths retain existing structural equality, evaluation order, immutable captures
and budgets. Generic public host calls remain forbidden; concrete wrappers use
the existing validated host ABI.

`T: Comparable` permits equality and the existing numeric comparison operators
`<`, `<=`, `>`, `>=` between operands of the same type. Only int, float and
other Comparable parameters qualify. Float comparisons retain ordinary NaN
and signed-zero behavior. A Comparable parameter satisfies Equatable, but
the reverse is invalid. The same checks apply to functions, records, enums
and specialized function values. User-defined traits, multiple bounds and
arithmetic constraints remain deferred.

## 26. Developer tools and portable library (2026-12-11)

- Pure builtins asciiLower, asciiUpper and reverseString take and return string.
  Case conversion only changes ASCII letters. Reversal uses Unicode scalars.
  indexOf and lastIndexOf take two strings and return the first or last matching Unicode scalar index, or -1. An empty needle matches at 0 and length(text) respectively. Overlapping matches count.
  reverseList(List<T>) returns a reversed immutable List<T>. sortedInts(List<int>)
  sorts ascending. isLeapYear(int) and daysInMonth(int, int) use proleptic
  Gregorian rules, months 1 through 12, invalid months return 0.
- jsonEncode(value) returns Option<string> using the existing host JSON shapes.
  jsonDecode(string) needs a contextual Option<T> with a concrete data type
  (no unresolved generic parameters, even if Equatable) and returns None for invalid
  JSON or incompatible data. No host authority, closure or range can be decoded.
  Use exact record shapes, tagged options/enums, arrays for tuples/lists/maps.
  Object order and numeric spelling are not contracts. Text limit 4 MiB,
  100,000 values and existing aggregate depth limits apply. Values under repeated
  object keys count too, although only the last one is kept (since 0.5).
  Every string and object key must hold Unicode scalar values, so an escaped
  lone surrogate such as `"\ud800"` makes the whole document invalid. Before 0.5,
  JavaScript accepted one in a key that was not read.
- `jsonDecodeAt(text: string, path: List<string>)` uses the same concrete
  `Option<T>` context and validates the entire JSON document against the same
  limits. Each segment selects an exact object key or a zero-based array
  index written in ASCII decimal without signs or leading zeros. An empty
  path selects the root. Only the selected value must match T. Invalid JSON,
  missing keys, invalid indices, traversal through a scalar and incompatible
  values return None.
- await httpRequest(Http, method, url, headersJson, body) requires the http
  effect and returns Result<(int, string, string), HostError> for HTTP status,
  response headers as JSON and response text. All four input arguments after
  the capability are strings. Preserve httpGet and its existing callback ABI.
  createHttpCapability(get, { request, signal }) accepts an optional request
  callback receiving these four strings and signal, returning serialized Result.
  A GET-only adapter returns Err(HostError.Failure) for httpRequest without
  invoking the legacy callback.
  Provide an opt-in Fetch adapter with exact origin allowlist, bounded body,
  deadline, no redirects or ambient credentials, GET/HEAD/POST/PUT/PATCH/DELETE/
  OPTIONS support, validated header object and cancellation. Non-2xx responses
  remain responses. No ambient network access.
- ubi test [entry.ubi] [--root dir] [--function name] [--json] defaults to tests/main.ubi.
  An optional exact exported test name selects one test. No match exits 1.
  Alternatively --filter selects names containing a nonempty case-sensitive fragment.
  With --list, print names in source order without execution. JSON returns a tests array of strings.
  In declaration order run exported test_ functions in that module. Require
  concrete pure synchronous () -> bool, or (since 0.6 development)
  (store: Storage) -> bool effects(storage), which receives a new empty in-memory
  store for each test. Run each in the native interpreter with a fresh budget. False, faults, invalid signatures, no tests or compiler
  errors exit 1. Report all outcomes unless --fail-fast stops at the first failure.
  Counts reflect executed tests. --fail-fast excludes --list. Operational errors exit 2. JSON reports
  passed, failed and tests with name, passed and optional error.
- ubi lsp uses JSON-RPC over stdio with Content-Length and UTF-16 positions.
  Support initialize, shutdown/exit, full text synchronization, compiler
  diagnostics for unsaved edits, completion, hover, definition and formatting.
  Resolve imports only inside the workspace. VS Code extension associates
  .ubi, provides syntax highlighting and starts the configurable local server.
- ubi mcp serves Model Context Protocol over stdio, one JSON message per line.
  Support stateless 2026-07-28 requests with server/discover, and initialize
  for 2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05. Each tool runs this
  CLI in a child process with a time limit of 1 to 600 seconds, 30 by default.
  Nonzero exits set isError. Cancellation or closed stdin stops a running tool.
  Only ubi_format writes to a project, and it requires root. run grants no host services.
- ubi skill [--global | --dir FOLDER] [--force] writes the embedded skill to
  ubi/ below .agents/skills and .claude/skills in the current or home folder,
  or below FOLDER. A differing file stops all writes unless --force is given.
- ubi add NAME PATH [--root dir] records a local library directory containing
  lib.ubi. Resolve PATH relative to the project. Install the checked reachable
  source graph under ubi_modules/NAME, imported via ordinary relative paths.
  ubi.lock.json pins source paths and SHA-256 revisions. ubi install restores
  missing pinned packages, ubi list shows dependencies, ubi remove NAME stops
  tracking without deleting sources. Reject source drift, symlink escapes,
  unsafe names and conflicting files. No lifecycle scripts or network required.

### Portable library packages and starter tests

New starter projects include tests/main.ubi with runnable domain examples.
The source library std/pattern exposes regexMatch(text, pattern) -> Option<bool>
for full-string matching of Unicode scalar literals, dot (any scalar), escaped
metacharacters, ASCII digit class \d and postfix ?, +, *. No grouping,
alternation, anchors, character sets or counted repetitions. Unsupported or
invalid syntax, patterns over 64 scalars and text over 256 scalars return None.
The empty pattern matches only empty text. No recursive backtracking.

The optional Node module std/files/node.mjs exports createFileStorage(factory,
paths) for use with the generated createAsyncStorageCapability. The trusted
host maps logical names to specific absolute regular-file paths. Ubi receives
only Storage authority. Reads return optional UTF-8 text and writes replace
one mapped file atomically. Reject unknown keys, final symlinks, non-files
and values over 4 MiB. Removal is disabled. Hosts supply trusted parent
directories. This adapter grants no directory enumeration or arbitrary paths.

## 27. Language ergonomics and editor outline (2026-12-12)

Named functions may omit the arrow before an explicit result type and may
replace a block with an equals sign and a tail expression (optional trailing
semicolon). For example, `fn twice(x: int) int = x * 2`. Existing annotation
requirements still apply. Contextual `type` is another spelling of `record`.
A contextual `interface Mapper<T> { map: fn(T) -> T }` declares a nominal
record requiring one or more function fields. Construct it explicitly with
callbacks. Normal generic bounds, inference, purity and visibility rules apply.

Inside async functions, `await (a(), b())` joins two or more direct async
calls as a heterogeneous tuple. Each branch follows normal await checks.
JavaScript starts branches in source order, shares the invocation budget,
waits for all branches and reports the first thrown fault in source order.
Result errors remain values. No sibling cancellation. Interpreter fixtures
execute sequentially with ordinary fault handling. Separate awaits stay sequential.

The syntax `await [a(), b()]` joins a nonempty list literal
of direct async calls returning the same T and produces `List<T>` in source
order. Each call requires its usual capabilities and effects. The same
settlement and cancellation rules apply as for tuple joins. Generated Rust
polls pending branches together. A native interpreter host may dispatch a
pair of direct HTTP calls on one client together when their other arguments
are string literals or local strings.

LSP document symbols list top-level declarations in source order with UTF-16
declaration and name ranges. Completion includes the new declaration spellings.

## 28. Readable control flow and host helpers (2026-12-12)

- `var x = value` means `let mut x = value`. Infix `and` and `or` and prefix
  `not` have the precedence and short-circuit behavior of &&, || and !.
  Use ! for negating a parenthesized expression when calling a function named not.
- Statement semicolons may be omitted at a line break after a complete
  statement or before a closing brace. Operators and postfix expressions
  continue a line. The last unterminated expression remains the block value.
  Parentheses around if, while and for headers are optional. Parenthesize
  ambiguous record literals in headers.
- `f"Hello, {user.name} ({count})"` interpolates names and dotted field paths
  using toString (string, int, bool). Double braces produce literal braces.
  Parenthesized expressions such as `f"Next {(n + 1)}"` may also appear
  inside braces, excluding comments. Since 0.6 they may contain braces and
  string literals, including other f-strings: `f"{(join(names, ", "))}"`.
  An interpolation ends at the brace that matches its opening brace. Braces
  inside a nested string do not count. It stays on one line.
  Ordinary quoted strings remain literal.
- Direct calls to named functions accept trailing scalar expression defaults
  (nonnegative int or float, string, bool, up to 1024 source bytes per
  literal). Put positional arguments before named ones. For
  `fn scale(n: int, by: int = 2) int { n * by }`, both `scale(n: 3)` and
  `scale(by: 2, n: 3)` evaluate to six. Evaluation follows parameter order.
- `[for x: int in items if x > 0 => x * 2]` filters then maps a list.
  Omit the guard to map all elements. The list expression runs once.
- `maybe ?? fallback` unwraps Some or evaluates the fallback on None.
  It associates to the right with lower precedence than logical OR.
- `(x, y) = (y, x);` evaluates the tuple once, then writes to distinct
  mutable variables. Nested targets and field writes are unsupported.
- `try call()` propagates a Result error or Option.None like postfix ?. For Result, alternatively
  `try call() catch err { fallback }` evaluates once, yielding the success
  payload or evaluating the recovery block with the error bound to err.
  A statement `fail message` returns Result.Err(message) immediately.
  Neither form handles runtime faults. `await call()?` applies propagation
  to the awaited Result. `maybe?.field` maps an Option of a
  record to an Option of the field, preserving None. Result propagation
  before field access remains supported.
- std/date/lib.ubi exposes validDate(year, month, day) and isoDate returning
  Option<string> for Gregorian years 1 through 9999. std/pattern adds
  regexSearch with regexMatch limits and syntax, matching any substring.
  std/net/lib.ubi adds async postJson(client, url, body) with httpRequest
  response type and HTTP effect, sending supplied JSON text as application/json.
  std/files/node.mjs accepts an optional third {readOnly:true} setting to deny
  writes. std/env/node.mjs createEnvStorage(factory, names, env = process.env)
  snapshots only listed environment names as read-only synchronous Storage.
  Missing listed names yield Ok(None), unknown names and mutations yield Err.

### Typed application packages

`@ubi/http` 0.2.0 adds `getJson`, `sendJson` and pure `decodeResponse`.
The caller supplies a pure `fn(string) -> Option<T>` decoder. A transport
failure retains its HostError. Non-2xx status takes precedence over body
decoding. Failed encoding prevents the host call. The original `postJson`
continues to return status, headers and text unchanged.

`@ubi/storage` provides `readJson`, `writeJson`, `loadJson`, `saveJson`
and pure `decodeStored`. A missing entry returns `Ok(None)`. An invalid
entry returns `Err(HostError.Decode(...))`. The original capability and
effect requirements apply transitively to these library calls.

Since 0.6 development, `insertJson` stores a value under the next ID of a named
collection, and `listJson` returns up to 100 records after an ID, oldest first. IDs start
at 1 and are not reused. `recordKey` gives the storage key of one record.

## 29. Scoped imports

A literal `@scope/name` resolves to `ubi_modules/@scope/name/lib.ubi` from
any module. Both components use ASCII letters, digits, underscores and hyphens,
cannot start with a hyphen and exclude Windows device names. Resolution is
case-sensitive. The compiler never reads a lockfile or fetches dependencies.

The default `universal` template shares `src/counter.ubi` across desktop, web and mobile
and bundles `@ubi/ui`. The `app` template preserves the previous web, CLI and mobile
hosts. `mobile` includes mobile and web,
`cli` includes a CLI host, and `library` creates `@local/NAME` with tests,
`lib.ubi` and a manifest. The `api` starter includes the bundled server and storage
packages. The `desktop` starter includes the bundled UI package, its editable
counter and a test at `tests/main.ubi`. Both include a lockfile for offline
restoration. All templates preflight paths before creation.

`ubi.package.json` declares name, numeric major.minor.patch version and
`exports` equal to `lib.ubi`. Optional dependencies map scoped names to
exact versions already installed. Optional generators map names to maps of
literal source text by destination. `ubi generate NAME [--dry-run]` checks
for conflicts and permits only new .ubi files under src or tests. No scripts
run. Managed installs pin the manifest and reachable source revisions.
`ubi install` restores in dependency order. `ubi add NAME [PATH] --source`
copies into src/vendor/NAME without changing the lock.

`ubi add @scope/name` selects a bundled library. PATH may instead specify
a local directory or git+REPOSITORY#COMMIT (HTTPS or local Git, full SHA-1).
`ubi publish` creates a new version file in the selected UBI_REGISTRY
directory. `ubi search [FILTER]` lists bundled and configured registry names
and versions. `ubi add @scope/name@VERSION` selects an exact registry release.

## 30. Experimental Rust library backend

`ubi build [entry.ubi] --backend rust` emits a dependency-free Rust 2021
library source file `ubi.rs` in the ordinary build directory (or --out-dir).
An explicit source entry or a project selecting the cli target is required.
Omitting --backend or choosing javascript retains the existing build.
Other commands reject --backend. This option never invokes an external compiler.

Entry-module exports become public functions named `ubi_<name>` returning
`Result<T, Fault>`. int, float, bool, string and unit map to i32, f64, bool,
owned String and (). Fault exposes code and message. Each call starts with a
nested-call depth of zero. Source arithmetic, short circuiting, evaluation order and
resource faults follow sections 1–14. The preview supports synchronous
non-generic scalar functions, named calls across modules, literals, locals,
assignment, unary and binary operators, blocks, if, return, while, break
and continue. Unsupported constructs anywhere in the loaded functions
(including builtins) report UBI0091 before writing output. Normal source
errors take precedence. No host bindings or application packaging are implied.

## 31. Rust collections, functions and platform builds

This section extends §30. Rust builds support owned lists, insertion-ordered
maps, records, enums, tuples, Option and Result, pattern matching, for loops,
generic functions, function references and captured closures. The typed Rust
library keeps the ubi_ export prefix. Loops over a string visit one
scalar at a time (since 0.5). Standard library coverage includes
toString for int/bool/string, parseInt, length, join, append, map, filter,
fold, find, mapEmpty/Set/Get/Has/Remove/Keys/Values and range. Unsupported
builtins still produce UBI0091. JSON codecs use the shapes and limits of
§28. Encoding accepts generic data constrained by `Equatable`. Generated
Rust uses a `JsonWrite` bound on constrained parameters in programs that
encode JSON. Decoding needs a concrete expected `Option<T>`. Generic APIs
can take a decoder function supplied at the concrete call site.
The Rust host callback for httpRequest accepts method, URL,
headers JSON and body and returns the status, headers JSON and response body
as a JSON array in Ok(Some(text)), or a HostError. Async functions expose Rust
futures. Hosts supply Storage and Http capabilities explicitly. No implicit
network or filesystem access is granted.

Generated Rust checks the 32-level aggregate limit on construction and at
exported function inputs. Scalars and functions cost zero levels. Lists,
records, tuples, maps, options and enums each add one to the deepest child,
including one level for empty aggregates. Exceeding 32 raises `UBI-R0005`
even when the constructed value is discarded. Rust hosts represent maps
as `UbiMap<K, V>` so entry pairs do not count as Ubi tuples.
The serialized map format is unchanged.

Since 0.6, `UbiMap` keeps an index of its keys, so its entries are private.
Rust hosts write `UbiMap::from(entries)` instead of `UbiMap(entries)`. Keys must
be unique. Replace `map.0` with `map.entries()` to read the pairs in order, or
`map.into_entries()` to take them. `get`, `insert`, `remove`, `len` and
`is_empty` work on the map directly. In 0.5, `UbiMap` had one public field, a
`Vec<(K, V)>`.

Recursive enum payloads that would create an infinite Rust layout use
`Box<T>` in generated Rust. This applies to direct and mutual recursion,
including generic enums. Lists and maps already provide indirection.
Boxes add no Ubi aggregate levels and do not change the JSON representation.
Pattern matching checks nested payloads and guards before moving bindings.

Since 0.5, tuples of more than 12 elements are generated structs
such as `Tuple13(a, b, ...)`, because Rust implements equality for at most 12.
Records and enums with a type parameter that no field stores carry a
`PhantomData` marker. For such records, Rust hosts set the extra field with
`phantom: std::marker::PhantomData`. JSON omits it.

Rust library hosts use the same `Host` callback for synchronous and
asynchronous storage. The operation names `storageGet`, `storageSet` and
`storageRemove` receive the key, followed by the value for set. Return
`std::future::ready` wrapped in `Box::pin`, with `Ok(Some(text))` for a
found value, `Ok(None)` for a missing key or successful write/removal,
or `Err(HostError)`. Synchronous calls poll once. Pending callbacks are
dropped and return HostError.Failure. Use the Async operations for deferred
work. Native file grants retain their separate restrictions below.

`ubi build ENTRY --backend native` and `--backend wasm` compile the same
library via rustc for the current host or wasm32-unknown-unknown. Require
a synchronous exported main with no arguments returning int, bool, float,
string or unit. Native writes ubi-app (ubi-app.exe on Windows), prints the
result with a newline, and exits nonzero on a fault. WebAssembly writes
ubi.wasm with run() returning the UTF-8 output length (negative for faults)
and byte(index) returning an output byte until the next run. Fault output
is the stable fault code. No JS runtime is linked. Unsupported entry shapes
fail before output. JS remains the default for all application packages.

`ubi package [ENTRY] --target cli|desktop --standalone` uses the native
CLI or compiled desktop entry contract respectively. It writes a host
executable named `ubi-app` (`ubi-app.exe` on Windows) under
`.ubi-dist/<target>/standalone/` or directly in the supplied `--out-dir`.
`--target desktop` implies `--standalone`. Compiled desktop packages keep a
build cache in `cache/desktop` under Ubi's data folder (since 0.5).
`--fast` compiles the app without optimization and behaves the same (since
0.5). It requires a desktop package without `--msi`. Packages that embed
sources accept it with no effect.
`--target cli --standalone` embeds the checked
sources with the interpreter and needs no Rust toolchain. Entry shapes, printed
values and exit codes match the native backend. A lone `--licenses` argument
prints runtime notices instead of starting the program. `--backend native` or
`--icon` compiles with rustc.
Compilation errors preserve the previous executable. Other targets and
duplicate standalone flags are rejected.

0.6 development: `ubi build ENTRY --backend native --fast` may compile without
rustc. Output, faults and exit codes match the native backend. A program that
the fast route does not support compiles through rustc, with a note on stderr
unless `--json` is set. It requires a CLI built with the `cranelift` feature
and is rejected by other CLIs and backends.

Native executables additionally accept an exported synchronous
`main(args: List<string>)` returning one of the scalar types above or
`Result<string, string>`, with the exit codes `run` uses. The
operating system's arguments after the executable name become an ordered
list of strings, including empty arguments and literal flags. Invalid UTF-8
arguments cause exit status 2 before any Ubi code runs. This entry point
does not grant filesystem access.

Native scalar entry points may take a final `Console` parameter, alone
or after `List<string>`. These entries may also return `Result<unit, HostError>`
or `Result<string, HostError>`. Each consoleLog writes the supplied text
and a newline to stdout and flushes it. Write failure returns HostError.Failure.
Unit success prints no extra line. Other successes print the returned value
once. Unhandled host errors print their message to stderr and exit 1.
The Rust library accepts an explicit `Console` callback of type
`Rc<dyn Fn(&str) -> Result<(), HostError>>` receiving the original text.

The native file-report entry point is an exported synchronous
`main(title: string, files: Storage) -> Result<string, HostError>`. The
first argument supplies the title. Repeated `--read-file key=path` and
`--create-file key=path` options grant access to named UTF-8 files up to
1 MiB. A create grant does not permit reading, overwriting, or removing
files. Unlisted keys, duplicate grants, and removal are refused. Programs
receive keys, not filesystem paths. A successful return prints its string;
invalid invocation exits 2 and a host or runtime failure exits 1. The
WebAssembly and mobile targets do not accept either native entry shape.

For joined async calls, poll all branches in source order
and wait for all before returning the first fault in source order.
Async host operations supported here are httpGet, storageGetAsync,
storageSetAsync and storageRemoveAsync. Network and storage remain injected.

### List operations across backends

`anyMatch`, `allMatch`, `findIndex` and `countWhere` take a `List<T>`
and a pure `fn(T) -> bool`. They visit items in order. Under a work limit
each visited item costs one step before its callback runs. The first three stop as
soon as the result is known. On an empty list their results are false,
true, -1 and 0 respectively. Indices are zero based and a failed search
returns -1.

`sliceList(items, start, end)` returns a new list for the half-open
interval with both integer bounds clamped to the list length and zero.
Reversed intervals are empty. `concatLists(left, right)` preserves order
and requires lists of the same element type. Neither changes its inputs.

## 32. Compiled desktop preview

`ubi build ENTRY --backend desktop` writes an isolated Cargo project in
`desktop/` under the output directory. It uses the checkout's native UI
renderer and compiles the Ubi init, update and view exports to Rust. The
host enforces the existing event binding and disabled-state checks. The
preview requires an available source checkout and Rust toolchain. Do not
overwrite an existing project. A capture mode renders the first view to PNG.

## 33. ARM64 native libraries

`ubi build ENTRY --backend android` and `--backend ios` cross-compile the
§31 synchronous scalar main contract as Rust static libraries for
aarch64-linux-android and aarch64-apple-ios respectively. The outputs are
libubi_android.a or libubi_ios.a plus ubi.h. Expose int32_t ubi_run(void)
and uint8_t ubi_byte(uint32_t) with the same signed UTF-8 length convention
as WebAssembly. Read on the invoking thread before the next call. Indices
outside the result return zero. Each host must link its own platform SDK
and supply the application lifecycle. Project mode uses --target mobile.

With `--app`, the Android backend creates a fresh `android/` project with
the archive, header, JNI bridge and Activity. The iOS backend creates
`ios/UbiApp.xcodeproj` with a SwiftUI lifecycle, device archive and
`ubi.h` bridging header. Each launch or rerun performs
one call off the UI thread and reads the complete result on that thread.
The shell displays signed-length faults separately and limits output to
4 MiB. Generation refuses to overwrite an existing project.

### Compiled mobile UI preview

`--app --ui` on Android and iOS uses the synchronous desktop exports
from §32 in place of scalar main. The generated library has a separate
C interface described in its own `ubi.h`. A screen owns its model and
validated view. Create one handle per screen and serialize calls on the UI
thread. Sending null initializes or refreshes the screen. For an event,
send a UTF-8 JSON object containing `key`, `tag`, and an optional `value`.
The runtime resolves the message against the current visible node.
It rejects unregistered, disabled and busy controls. Text inputs accept
strings, toggles accept booleans and sliders accept integers from 0 to 100.
Option items always use their registered option. Only successful updates
with a validated view commit state. Input and rendered output each have
a 4 MiB limit. Copy the reply before another call and destroy the handle
when the screen closes. Never mix the UI and scalar archives or headers.

Only the top dismissible dialog, alert dialog, listbox or menu accepts
events while modal. Snapshots expose its key in `modal`. For tabs marked
with group role `navigation`, `route` is the selected tab key and `back`
is the previous available tab key. Hosts send `Select` to navigate back.

Sending `{"tag":"Save"}` outside a modal returns `{"state":model}` within
the same 4 MiB limit. A fresh handle accepts this object before initialization.
Restore must decode the typed model and validate its view before committing.
`--state-key` opts the generated UI host into local preference storage.
Keys contain 1–64 ASCII letters, digits, dots, underscores or hyphens.

`--mobile-config FILE` applies only to `--app --ui`. The JSON profile
contains an application `id` and optional `routes` and `actions` maps.
Routes map URL names to tab keys. A `Route` event on the selected navigation
tab delivers a parameter through the enabled group's registered Input
binding. Parameters contain 1–128 ASCII letters, digits, underscores or
hyphens. Device actions map control keys to fixed HTTPS GET endpoints or
the operations listed in [Tasks](docs/TASKS.md). The host starts an action
after successful activation and returns its result through Input. The
reducer remains synchronous. Host operations may complete later.
The `restoreAuto` action opts the profile into OS-scheduled local snapshots
and requires `--state-key`. Automatic and manual snapshots are independent.
Execution time is controlled by the OS.

The compiled desktop backend also accepts `--state-key`. It validates a
saved model with the view before loading it and replaces the JSON file
after validating each changed view. Files are limited to 4 MiB.

## 34. Shared form controls

Button, TextInput, Checkbox, Switch and Select retain controlled Ubi events.
Select exposes a named listbox with a visible selected value. Up or Down on
a closed trigger requests opening. Activating the open trigger dismisses it.
Only enabled options participate in keyboard navigation. Choosing an option
or cancelling restores trigger focus. Native input captions match web captions
unless a preceding label already names the field. Reduced motion keeps state
and focus changes visible without interpolating them.

Ubi UI Grid accepts optional `CollapseAt(int)` (1-32768 logical pixels). At or below the threshold it uses one column. Without this property, both hosts retain the declared column count. The threshold is compared with the native viewport or browser mount width.

## Expression and binding extensions

Loop ranges `a..b` and `a..=b` lower to range(a,b) and range(a,b+1). Inclusive upper bounds require a representable successor.
Mutable names accept +=, -=, *= and /= with the ordinary binary operator rules.
The item annotation in a list comprehension can be omitted when the input establishes its element type.
Default expressions can combine scalar literals using arithmetic, comparisons, boolean operations and string concatenation. Names and calls are excluded.
Record bindings such as `let {x, y: height} = point;` evaluate the initializer once and bind immutable fields.
Dot calls pass the receiver as the first argument. `x.f(a).g()` means
`g(f(x, a))`. If the receiver is a record whose field `f` has a function
type, `x.f(a)` calls that field instead, so new builtins cannot change
existing field calls. Use `f(x, a)` to call the function in that case.
Fields of other types do not take part. Plain field access and enum
constructors keep their existing meaning. Evaluate the receiver once.
Since 0.5, `f` can also be a local function value, which shadows a
declaration or builtin of the same name. A function field still takes priority.

The pipeline `x |> f |> g` evaluates as `g(f(x))`. A stage may supply
additional arguments. `x |> f(a, b)` means `f(x, a, b)`, with the input
evaluated once as the first positional argument. Ordinary call rules for
types, labels, defaults and evaluation order apply. `x |> f()` means
`f(x)`. Use `(x |> f)(a)` to invoke a function returned by a stage.

## Refinement types

`type Age = int where 0 <= value && value <= 150` declares a nominal
type with one immutable field, `value: int`. For a string, compare
`length(value)` in Unicode scalar values. Each constraint compares the
subject and a signed 32-bit integer literal using `<`, `<=`, `>` or `>=`
in either order. Combine constraints with `&&`. Empty ranges, other
predicates and other base types are errors. Bounds are inclusive after
normalizing strict comparisons. There is no implicit conversion.

Construction and record updates require a literal in range. Other inputs
use `refine(input)` with an expected `Option<T>` for a concrete refined T.
The input must have the base type. Evaluation returns `Some` with the
wrapped value on success or `None` otherwise. JSON and host inputs use
the same one-field record shape, including inside aggregates. Decoding
rejects violations. Generated Rust exposes a checked `try_new` constructor
and a read-only `value()` accessor. Inspection reports the base and
normalized minimum and maximum.

## Setup command

`ubi setup` is available in builds with the `native-ui` feature. Other builds
exit 2. `setup --probe` prints nothing and exits 0, which install scripts use
to detect support. Without `--yes` or `--dry-run` it needs a terminal.

Actions run in order. A failed extra is reported and later ones continue.
Exit codes are 0 when Ubi is installed, 1 when it is not, 2 for invalid
arguments and 130 when cancelled. Downloads use HTTPS and take effect only
after their SHA-256 matches. Google's SDK license requires typed acceptance
and is never accepted for the user. `setup.json` in Ubi's folder records what
was installed. Uninstalling removes only recorded items and keeps the Android
SDK and Rust. `ubi dev --android --native` prefers the recorded Gradle and JDK
and sets `JAVA_HOME` for that process only.

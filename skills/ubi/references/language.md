# The Ubi language

Every example compiles. The text block after an example is what `ubi run main.ubi --engine interpreter` prints.

## Values and names

`let` can't be changed, `var` can. Types are `int` (32 bits), `float`, `bool`, `string` and `unit`, written `()`.

```ubi
// main.ubi
export fn main() -> string {
    let city: string = "Porto"
    var score = 10
    score += 5
    let half = 7 / 2
    let price = 2.5 * toFloat(3)
    let whole = toInt(round(price)) ?? 0
    f"{city} {score} {half} {whole} {(length(city))}"
}
```

```text
Porto 15 3 8 5
```

- An `int` that overflows or is divided by zero stops the program. Store money as whole cents.
- Convert with `toString(int or bool)`, `parseInt(text)`, `parseFloat(text)`, `toFloat(int)` and `toInt(float)`. The parsers and `toInt` give an `Option`. A `float` can't be turned into text.
- `&&`, `||` and `!` can also be written `and`, `or` and `not`.

## Text

For string interpolation, put `f` in front of the text. An f-string takes `string`, `int` and `bool`. `{name}` and `{person.name}` work directly, anything longer needs parentheses. Before Ubi 0.6, quotes can't appear inside `{ }`, so name the value first. Write `{{` and `}}` for real braces.

```ubi
// main.ubi
export fn main() -> string {
    let words = "red,green,blue".split(",")
    let joined = words.join(" + ")
    let short = slice("banana", 0, 3)
    let has = contains("banana", "nan")
    let clean = trim("  hi ").asciiUpper()
    let swapped = replace("a-b-c", "-", " ")
    f"{joined} {short} {has} {clean} {swapped}"
}
```

```text
red + green + blue ban true HI a b c
```

## Functions

The last expression is the result. `return` leaves early. `value.f(x)` means `f(value, x)` for any function. Parameters with a default come last. Exported, generic, async and recursive functions must state their result type.

```ubi
// main.ubi
fn price(cents: int, count: int = 1, discount: int = 0) -> int {
    if count == 0 { return 0 }
    cents * count - discount
}

fn double(n: int) -> int = n * 2

fn twice(f: fn(int) -> int, n: int) -> int { f(f(n)) }

export fn main() -> string {
    let sale = price(250, count: 4, discount: 100)
    let more = 5.double()
    let grown = twice(n => n + 10, 1)
    f"{sale} {more} {grown}"
}
```

```text
900 10 21
```

An arrow function keeps the values it saw when it was made. It can't change outer names or use `?`.

## If and loops

`if` gives a value when it has an `else`. A condition must be a `bool`. `1..3` stops before 3, `1..=3` includes it. `while`, `break` and `continue` work as usual. To get the index of each list item, loop over `0..length(items)`.

```ubi
// main.ubi
fn grade(score: int) -> string {
    if score >= 90 { "great" } else if score >= 50 { "passed" } else { "failed" }
}

export fn main() -> string {
    let names = ["Ada", "Bob"]
    var lines = ""
    for i in 0..length(names) {
        let name = names[i] ?? ""
        lines += f"{(i + 1)}.{name} "
    }
    for word in names {
        if word == "Ada" { continue }
        lines += word
    }
    f"{lines} {(grade(60))}"
}
```

```text
1.Ada 2.Bob Bob passed
```

## Lists

`items[i]` gives an `Option`. `append` and `set` return new lists, and `set` gives an `Option`.

```ubi
// main.ubi
export fn main() -> string {
    let cents = [250, 1200, 80, 990]
    let none: List<int> = []
    let first = cents[0] ?? 0
    let big = cents.filter(c => c >= 900).map(c => c / 10)
    let total = cents.fold(0, (sum, c) => sum + c)
    let found = cents.find(c => c < 100) ?? 0
    let longer = append(cents, 5)
    let changed = set(longer, 0, 1) ?? longer
    let start = changed[0] ?? 0
    let squares = [for n in [1, 2, 3, 4] if n % 2 == 0 => toString(n * n)]
    let text = squares.join(" ")
    f"{first} {(length(big))} {total} {found} {start} {(length(none))} {text}"
}
```

```text
250 2 2520 80 1 0 4 16
```

## Maps

Keys are `string`, `int` or `bool` and stay in the order they were added. Other functions are `mapHas`, `mapRemove`, `mapValues` and `length`.

```ubi
// main.ubi
fn countWords(text: string) -> Map<string, int> {
    var counts: Map<string, int> = mapEmpty()
    for word in text.split(" ") {
        let before = mapGet(counts, word) ?? 0
        counts = mapSet(counts, word, before + 1)
    }
    counts
}

export fn main() -> string {
    let counts = countWords("the cat and the hat")
    let the = mapGet(counts, "the") ?? 0
    let names = mapKeys(counts).join(",")
    f"{the} {names}"
}
```

```text
2 the,cat,and,hat
```

## Records and tuples

Give every field. `...old` copies the others. `==` compares all fields.

```ubi
// main.ubi
record Book { title: string, pages: int, read: bool }

fn hours(minutes: int) -> (int, int) { (minutes / 60, minutes % 60) }

export fn main() -> string {
    let book = Book { title: "Dune", pages: 412, read: false }
    let done = Book { ...book, read: true }
    let { title, pages: count } = done
    let (h, m) = hours(135)
    let same = book == done
    f"{title} {count} {done.read} {same} {h}:{m}"
}
```

```text
Dune 412 true false 2:15
```

## Enums and match

`match` needs parentheses and must cover every case. `_` covers the rest. A condition goes in `if ( )`.

```ubi
// main.ubi
enum Payment { Cash, Card(string), Transfer(string, int) }

fn describe(payment: Payment) -> string {
    match (payment) {
        Payment.Cash => "cash",
        Payment.Card(last4) => "card " + last4,
        Payment.Transfer(bank, days) if (days > 3) => bank + " is slow",
        Payment.Transfer(bank, _) => {
            let name = trim(bank)
            f"{name} is quick"
        }
    }
}

export fn main() -> string {
    [Payment.Cash, Payment.Card("4242"), Payment.Transfer("Caixa", 9)].map(describe).join("; ")
}
```

```text
cash; card 4242; Caixa is slow
```

## Missing values and errors

`Option<T>` is `Option.Some(value)` or `Option.None`. `Result<T, E>` is `Result.Ok(value)` or `Result.Err(reason)`. `??` gives a fallback for an `Option`. `fail reason` returns an error at once. `?` takes the value or returns the error from the current function, which must return the same kind.

```ubi
// main.ubi
fn parseAge(text: string) -> Result<int, string> {
    let age = parseInt(text) ?? -1
    if age < 0 { fail "not an age: " + text }
    Result.Ok(age)
}

fn older(first: string, second: string) -> Result<int, string> {
    let a = parseAge(first)?
    let b = parseAge(second)?
    Result.Ok(if a > b { a } else { b })
}

fn show(result: Result<int, string>) -> string {
    match (result) {
        Result.Ok(age) => toString(age),
        Result.Err(reason) => reason
    }
}

export fn main() -> string {
    [show(older("36", "41")), show(older("36", "x"))].join("; ")
}
```

```text
41; not an age: x
```

## Generics and checked types

`T: Equatable` allows `==`. `T: Comparable` also allows `<` and is for numbers. A checked type limits an `int` or the length of a `string`. `refine` checks a value while the program runs.

```ubi
// main.ubi
type Percent = int where 0 <= value && value <= 100

fn count<T: Equatable>(items: List<T>, wanted: T) -> int {
    items.filter(item => item == wanted).length()
}

fn show(input: int) -> string {
    let checked: Option<Percent> = refine(input)
    match (checked) {
        Option.Some(percent) => f"{percent.value}%",
        Option.None => "invalid"
    }
}

export fn main() -> string {
    let amount = count(["a", "b", "a"], "a")
    f"{amount} {(show(40))} {(show(140))}"
}
```

```text
2 40% invalid
```

## JSON

`jsonEncode` and `jsonDecode` work for records, lists, maps and enums and give an `Option`. The type you ask for decides what is accepted.

```ubi
// main.ubi
record User { name: string, age: int }

fn decode(text: string) -> Option<User> { jsonDecode(text) }

export fn main() -> string {
    let text = jsonEncode(User { name: "Ada", age: 36 }) ?? ""
    let user = decode(text) ?? User { name: "?", age: 0 }
    f"{text} {user.age}"
}
```

```text
{"age":36,"name":"Ada"} 36
```

## Async

```ubi
// main.ubi
async fn left() -> int { 1 }
async fn right() -> int { 2 }

export async fn main() -> int {
    let (a, b) = await (left(), right())
    a + b
}
```

```text
3
```

## Files, imports and tests

- `export` makes a function or type visible to other files. Everything else is private.
- Imports come first and use a path from the current file: `import { Item, total } from "./prices.ubi";`. Two files can't import each other.
- A package is imported by name: `import { readJson } from "@ubi/storage";`. Install it with `ubi add` first.
- Every exported function in `tests/main.ubi` whose name starts with `test_`, takes nothing and returns `bool` is a test. `true` means it passed.
- Test the empty case, the largest accepted value, the first refused value and each bug you fix.

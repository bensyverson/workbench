# Bench: a small language

**Read to the end**: this file is longer than one read of an agent's file tool, and its last section is "Decided". A reader that returns part of a file must be called again from where it stopped.

**This is the spec.** The parser, checker and interpreter in `crates/bench-syntax`, `bench-check` and `bench-eval` are built to it, and their tests and diagnostics cite its rules by id. A change to the language edits this file and its tests together. Modules (builders, names, language blocks, ports, files, `Param`) are not in it; their spec is [MODULES.md](MODULES.md), whose ids never repeat one of this file's.

**Rule ids.** Every rule starts with an id in bold brackets, `**[area.name]**`, as in `**[lines.edition]**`. An id is stable: reword a rule freely, but keep its id, and never reuse a retired one. The functions in the two function tables are cited as `[str.fn.<name>]` and `[list.fn.<name>]`.

Bench is a language for computation that must give the same answer in a browser, in C, in wasm and on a GPU. It is a small language of its own, and its few rules are meant to be learned in one sitting.

**[guarantee.runs]** **The guarantee:** if the checker accepts a program, it runs. A function may fail on purpose, as a value its caller handles (Failure, below). The only stops at run time are named traps: an index out of range (which includes taking an item from an empty list), an integer result that does not fit its type, an integer division by zero, a conversion of a value that does not fit (`int(<x>)` of a non-whole or too-large float), a push or `+` past a list's `max`, or a new key past a map's `max` (`capacity`), an integer `**` with a negative exponent (`negative-exponent`), and the host's budget for steps, call depth and memory cells, and running out of the memory the host gives the run (`memory`, on the engines that compile it: `[decide.trap-names]`). There are no exceptions.

**[guarantee.placeholders]** Syntax shown as `<name>` is a placeholder. Where a placeholder touches an operator or a bracket, this page puts a space between them (`0 ..< <n>`, `Set< <T> >`); the spaces are optional in code (`0..<n`, `Set<String>`). Files end in `.bench`.

## Lines and files

- **[lines.edition]** **The first line of every file is `bench 1`**, the edition the file is written in.
- **[lines.statements]** **No semicolons.** A newline ends a statement. A statement continues onto the next line only when its line ends with an operator, a comma or an open bracket, or when the next line starts with `.` or `?.` (a chain).
- **[lines.trailing-commas]** Trailing commas are allowed in lists, maps, calls, records, enums and unions.
- **[lines.comments]** Comments: `//`. A doc comment is `///` on the line before a declaration.
- **[lines.imports]** **Imports.** `use <package> { <name>, <name> }` after the edition line for a package, named bare, or `use "<file>.bench" { … }` for a file, by its quoted path. The quoted form is only for files: `use "<package>"` is refused (A090) with a fix that writes `use <package>`, and an unquoted path (`use geo.bench`) is a syntax error. Nothing enters scope bare that the braces don't name. `<name> as <other>` renames one on the way in, a type as well as a function. `use <package>` with no braces brings no bare names: every export is reached as `<package>.<name>`. `<package>.<name>` also reaches a name the braces imported.
- **[lines.core-prelude]** **The core is a prelude.** Its names (`min`, `max`, `abs`, `sqrt`, `pi`, …) are in scope in every file, but your own declarations and the names you import take their place: a file that imports a `min` and calls `min(…)` gets the imported one. `core.<name>` always reaches the core's, so write `core.min(<a>, <b>)` where you have shadowed `min`.
- **[lines.clash]** **A clash between two of your own sources is refused.** When two `use`d packages, or a `use`d package and your own declaration, give one name, a use of the name is refused until it says which: `<package>.<name>` (or `<file>.<name>`), or rename one with `as`. This holds for types, functions, constants and name kinds alike.
- **[lines.pub]** Declarations are private to their file unless marked `pub`, which goes first: `pub fn …`, `pub record …`, `pub let …`. A package's files share `pub` declarations among themselves *through `use`*: another file reaches a `pub` name only by `use "<file>.bench" { <name> }` (`[lines.imports]`), and a name it does not import is not in scope, as it would not be for a file of another Program; `export` shares one beyond the package (MODULES.md, `[pkg.export]`).
- **[lines.constants]** **Top-level constants:** `let <NAME>: <T> = <value>`, the type written (A034 without it, with the edit for a literal; unlike a local `let`, which takes its value's type). The value may be any expression that uses no `var` (calls included: `Set([<a>, <b>])`, `<f>(<CONST>)`); it is computed once, before the program runs, and never changes. A constant may not fail. There are no top-level `var`s.
- **[lines.alias]** **Type aliases:** `type <Name> = <T>`.
- **[lines.keyword-fields]** Keywords may be field names: `<r>.type` is fine, and `.(type: <v>)` and `<f>(type: <v>)` may label one.
- **[lines.eval-order]** Expressions are evaluated left to right, arguments included.
- **[lines.decl-order]** Top-level declarations may come in any order, and functions may call each other in a cycle.

## Types at a glance

**[types.table]**

| Type | Values |
|---|---|
| `int` | a 32-bit signed integer, the default |
| `u8`, `u16`, `i16`, `u32` | sized integers, for bytes, hashes and small targets |
| `i64`, `u64` | 64-bit integers, for epoch milliseconds, file sizes and counts past 2^31; `int` stays 32 bits (`[num.wide]`) |
| `f64`, `f32` | 64- and 32-bit floats |
| `bool` | `true`, `false` |
| `String` | text |
| `Char` | one code point, literal `'<c>'` |
| `[<T>]` | a list |
| `[<K>: <V>]` | a map |
| `Set< <T> >` | a set (the outer `<` `>` are literal: `Set<String>`) |
| `Bytes` | a list of `u8`, packed: a byte takes one byte, and a run charges one cell per 16 (`[decide.budgets]`) |
| `(<T>, <U>)` | a tuple |
| `vec2`, `vec3`, `vec4` | small vectors of `f64` |
| `<T>?` | a `<T>` or `none` |
| `(<T>, <U>) -> <R>` | a function |
| `record`, `enum`, `union` | declared below |

## Values

- **[values.copy]** **Every value is copied when it is assigned or passed.** `let <b> = <a>` and then changing `<b>` never changes `<a>`, for records, lists, maps, strings and everything else. A copy costs nothing until one of the two is changed. There are no references.
- **[values.share-by-id]** **To share something, store an id.** Keep the items in one list or map that the state owns, and keep the index or key wherever the item is needed: `<state>.<items>[<id>]`. A missing key gives `none`, never a crash.
- **[values.recursive-types]** **Types may contain themselves.** A record may hold a list, map or optional of its own type (a tree): `record <Node> { <kids>: [<Node>] }`. A union's case may hold its own union directly, or in a list, map or optional: `union <Expr> { <not>(<e>: <Expr>), <seq>(<items>: [<Expr>]), <lit>(<v>: int) }`. Two declarations may contain each other the same way.

## Numbers

- **[num.literal-place]** **A literal takes the type its place needs.** In `let <x>: f64 = 2`, the `2` is an `f64`. In `<f> * 2` with an `f64` `<f>`, so is the `2`. In `max(1, <f>)` with an `f64` `<f>`, so is the `1`. In `(<f> + 1) * 2` with an `f64` `<f>`, both literals are `f64`. **A place is anywhere the type is known:** an item of a list literal whose type is known, a `return`, an argument, a record's field, and each arm of an `if` or `match` whose type is declared (`let <x>: f64 = if <c> { 0 } else { 1 }`).
- **[num.literal-default]** With no context, `3` is an `int` and `3.0` is an `f64`.
- **[num.literal-syntax]** Exponents are written `1e-6`. Hexadecimal is `0x<digits>` (`0xd800`), an integer of whatever integer type its place needs.
- **[num.no-mix]** **Two types never mix.** `<int> + <f64>` is refused, and so is `<u8> + <int>`.
- **[num.convert]** Convert by naming the type: `f64(<n>)` is exact for an integer of at most 53 bits (`[num.wide]` for the 64-bit ones), and so is any conversion to an integer type that holds every value of the source (**widening**: `int(<u16>)`, `u32(<u8>)`). Every other conversion (`int(<x>)` of a float, `u8(<n>)` of an `int`) traps unless the value is whole and in range.
- **[num.wide]** **`i64` and `u64`** are integers like the others: checked arithmetic that traps `overflow`, `+% -% *%` and `+| -|`, bit operations, `**`, `abs`, `min` and `max`, ordered comparison (a `u64` as unsigned), and conversion by naming the type (`i64(<int>)` and `u64(<u32>)` are widening; `int(<i64>)`, `u64(<i64>)` and `i64(<u64>)` trap `conversion` when the value does not fit). A literal past 53 bits is exact (`9223372036854775807`, `0xffffffffffffffff`). **`f64(<i64>)` and `f64(<u64>)` trap `conversion` unless the integer is exactly an `f64`** (a value past 2^53 usually is not); the rounding form is **`f64RoundHalfEven(<n>)`**, the nearest `f64` with a half going to the even neighbor, named for its rule as `[num.round]` asks. `f32(<i64>)` is refused (rounding twice can differ from rounding once): go through `f64`. In JSON (a result, a port, state, a data file) a 64-bit integer is a string of digits (`"18446744073709551615"`), because the kit's JSON holds numbers as `f64`; a reader also takes a whole number of at most 53 bits. A `gpu` function that holds one is refused with `R002`. `{<n>}` prints them in full; a list of them has no text form (`[decide.interpolation-types]`).
- **[num.compare-types]** **No comparison across types without an explicit conversion.** `==`, `!=`, `<`, `<=`, `>` and `>=` take two operands of one numeric type, as every other operator does (`[num.no-mix]`): convert one side first (`f64(<n>) < <x>`, `[num.convert]`).
- **[num.operators]** Operators: `+ - * / % **`, unary `-`, comparisons `== != < <= > >=`, and compound assignment `+= -= *= /= %=`.
- **[num.div-rem-pow]** `/` on integers truncates toward zero. `%` is the remainder with the dividend's sign, on integers and floats (`-7 % 12` is `-7`; `5.5 % 2.0` is `1.5`), as in JavaScript. `**` is a power (`2 ** 10`; on integers the exponent must be 0 or more).
- **[num.wrap-sat-bits]** Wrapping on purpose: `+% -% *%`. Stopping at the type's limit: `+| -|`. Bit operations on integers: `& | ^ ~ << >>`.
- **[num.ieee]** Floats follow IEEE 754, so `-0 == 0` is `true` (print shows `0` for both). `inf` and `nan` are `f64` constants. `<x>.isNan` and `<x>.isFinite` test a float.
- **[num.math-fns]** Math functions, on either float type: `abs`, `min`, `max`, `floor`, `ceil`, `trunc`, `sqrt`, `exp`, `log`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan2`, `cbrt` (the cube root; a negative argument keeps its sign), `hypot` (two or three arguments, as `Math.hypot`), `sign` (-1 or 1, a zero keeping its sign, `nan` for `nan`, as `Math.sign`), `pow`, and the constant `pi`. `asin` and `acos` of an argument outside [-1, 1] give `nan`, as `sqrt` of a negative number does.
- **[num.math-bits]** **They give the same bits on every backend**, because Bench brings its own.
- **[num.minmax]** `min` and `max` give `nan` if either side is `nan`, and order `-0` below `0`, as JavaScript's `Math.min` and `Math.max` do.
- **[num.pow]** `pow` gives the same results as JavaScript's `Math.pow` on the values both get right; Bench's own is used everywhere, so it never differs between backends.
- **[num.abs-min-max-int]** `abs`, `min` and `max` work on integers too.
- **[num.round]** **Rounding names its rule**, because languages disagree about halves:
  - `roundHalfUp`: halves go toward +∞, so `-2.5` gives `-2.0`, as JavaScript's `Math.round`;
  - `roundHalfAway`: halves go away from zero, so `-2.5` gives `-3.0`, as Swift and C;
  - `roundHalfEven`: halves go to the even neighbor.

  There is no bare `round`.
- **[num.parse]** Parsing: `<s>.toF64()` returns `f64?` and `<s>.toInt()` returns `int?`, `none` unless the whole string is a number. `toF64` reads back everything a float prints as, including `inf`, `-inf` and `nan`, and accepts `.5` and `1.` ([decide.conversions]). It does not trim: `" 1"` and `""` give `none` (JavaScript's `Number` gives 1 and 0, so a port of it marks DIFFERS).

## Calls on a value

- **[call.ufcs]** **`<a>.<f>(<b>, <c>)` means `<f>(<a>, <b>, <c>)`.** It finds the functions named `<f>` in scope, by `use` or in this file, whose first parameter takes `<a>`'s type. So `sqrt(<x>)` and `<x>.sqrt()` are the same call. "By `use`" means a name that is in scope bare (`use "<file>.bench" { <f> }`): a function reached only through the qualifier of a `use` with no braces is `<qualifier>.<f>(<x>)` and is not found by `<x>.<f>()` (`[lines.imports]`). A function that returns a new value chains, and that is how Bench builds a value step by step:

  ```
  fn <start>(<args>) -> <T> { … }
  fn <step>(<v>: <T>, <args>) -> <T> { … }    // returns a new <T>
  let <result> = <start>(…).<step>(…).<step>(…)
  ```

- **[call.no-overloading]** There are no methods, no classes and **no overloading**. One name means one function in a scope. When two functions named `<f>` come from two of your sources (two packages, or a package and your own file), a call is refused until it names which (Lines and files: `<package>.<f>(…)`, or `as`); one from the core is simply shadowed, and `core.<f>(…)` reaches it.
- **[call.local-shadows]** A parameter or local may take a library function's or constant's name (`tan`, `count`, `inf`). Inside its scope the name means the local.
- **[call.args]** Arguments are passed by position. A parameter with a default may be left off the end. A top-level function can be passed by name as an argument: `<xs>.map(<fnName>)`.

## Changing a value in place: `inout`

**[inout.syntax]** A parameter marked `inout` may be changed, and the change is seen by the caller. It is marked at both ends:

```
fn <name>(<p>: inout <T>, <q>: <U>) -> <R> { <p>.<field> = … }
<name>(&<v>, <q>)          // <v> must be a var
```

- **[inout.lifetime]** An `inout` parameter lasts only for the call. It cannot be stored, returned or assigned by a lambda.
- **[inout.one-place]** **One place, one name per call.** The checker refuses `<f>(&<a>, &<a>)`, `<f>(&<a>.<x>, <a>)` (a change and a read of overlapping places) and `<f>(&<xs>[<i>], &<xs>[<j>])`. Two different fields of one record are fine: `<f>(&<a>.<x>, &<a>.<y>)`. To swap two items, use `<xs>.swapAt(<i>, <j>)`. The same holds for a write to a place that goes through a map entry: its value may not pass that map, or a place holding it, as `inout` (`m["a", default: 5] += rem(&m)` is refused), since the value may change the map the place names.
- **[inout.call-on-value]** A call on a value cannot pass it `inout` to your own function: write `<f>(&<v>)`, not `<v>.<f>()`. The changing functions that lists, maps and sets bring (`push`, `removeFirst`, `truncate`, `insert`, `remove` …) are the exception: call them on the `var`, `<xs>.push(<x>)`.
- **[inout.pass-on]** An `inout` parameter may be passed on: inside `<f>`, `<g>(&<p>)` hands the same place to `<g>`.
- **[inout.no-function-type]** A function type cannot carry `inout`. A lambda's parameters are plain.
- **[inout.in-place]** **A change through `inout` is made at once, in place.** If the callee fails after changing it (Failure, below), the changes it made stay: the caller's `var` holds them whether the call gave a value or a failure. So a failing walk still leaves its counts in `<st>`, and the caller can report them.
- **[inout.read-vs-change]** **Pass what a call only reads as a plain value, and only what it changes as `inout`.** A copy costs nothing until it is changed, so a large read-only context passed by value is free:

  ```
  fn <walk>(<n>: <Node>, <ctx>: <Ctx>, <st>: inout <State>) -> <R> { … <walk>(<kid>, <ctx>, &<st>) … }
  ```

  `<ctx>` holds everything the walk only reads, passed by value; `<st>` is one record holding everything it changes (counters, limits used, output so far), passed `inout`. Two parameters, however much state there is.

## Strings

- **[str.interpolation]** `"<text>{<expr>}<text>"`: braces put the value of any expression in the string.
  - **[str.fixed]** `{<x>:.<n>}` prints a float with `<n>` decimal places, as JavaScript's `toFixed(<n>)`: it rounds the float's exact value, so `1.005` (stored just below) prints `1.00`, an exact tie goes away from zero, and a negative that rounds to zero keeps its sign (`-0.00`). `<n>` is 0 to 100, as `toFixed` takes; a larger literal is refused.
  - **[str.shortest]** A plain `{<x>}` prints the shortest decimal that reads back as the same number: `0.1`, `12`, `-3.5`, `1e+21`. Exponent form is used at 1e21 and above and below 1e-6, as JavaScript's `String(<x>)`. `-0` prints `0`, and a whole float prints without `.0`. `inf`, `-inf` and `nan` print as those words.
  - **[str.any-expr]** Any expression may go in the braces, string literals included: `"{<xs>.join(", ")}"`.
  - **[str.commas]** `{<n>:,}` prints a number with a comma every three digits (`3,000,000`); with decimals, `{<x>:,.<n>}`.
  - **[str.hex]** `{<n>:x}` and `{<n>:X}` print an integer in lower- or upper-case hexadecimal, with no prefix; `{<n>:0<w>x}` and `{<n>:0<w>X}` pad with zeros to at least `<w>` digits, `<w>` from 1 to 16. A negative prints its two's complement at its type's width: `{<-1>:x}` of an `int` is `ffffffff`, of an `i64` sixteen `f`s. A float is refused: convert it to an integer first.
  - **[str.escapes]** Escapes: `\{`, `\}`, `\"`, `\\`, `\n`, `\r`, `\t`. A `Char` literal takes the same escapes, and `\'`: `'\n'`, `'\''`. **These are all the escapes:** any other letter after a `\` is refused (E003), `\u` among them. Write the character itself — a file is UTF-8, so `"café"` holds café — or make a `Char` from its code point and interpolate it: `unwrap(Char(<n>), (<ch>) => <ch>, else: <fallback Char>)`.
- **[str.compare-join]** Strings are compared with `==` and joined with `+` (and `+=`).
- **[str.order]** **`<`, `<=`, `>`, `>=` order strings by code point**, and `Char`s by their code. So `<xs>.sorted((<a>, <b>) => <a> < <b>)` sorts strings by code point. (JavaScript's default sort compares UTF-16 units instead; the two orders differ only between a character past U+FFFF and one from U+E000 to U+FFFF. A port that keeps JavaScript's order compares `<s>.units`.)
- **[str.char]** `<c>.code` is a `Char`'s `int`, and `Char(<n>)` makes one. `<c>.isSpace` and `<c>.isDigit` test a `Char`.
- **[str.views]** `<s>.chars` is the string's code points, a list of `Char`. `<s>.units` is its UTF-16 code units, a list of `u16`. `<s>.utf8` is its UTF-8 `Bytes`, and `String(utf8: <b>)` returns `String?`. `String(units: <us>)` makes a string from UTF-16 code units (`String?`: `none` for a lone surrogate), so `String(units: <s>.units.slice(<a>, <b>))` slices in UTF-16 units. `<s>.length` is refused: say which unit you mean, `<s>.chars.count` or `<s>.units.count`.
- **[str.not-included]** No locale comparison. Simple case conversion and caseless search are the kit's `text` package (`use text { lower, upper, fold, equals, contains, startsWith, endsWith, find, findAll }`) and regular expressions its `regex` package (`use regex { compile, find, matches, findAll, replace }`); neither is part of the language. `bench/packages/text/README.md` says what the mappings are and where they differ from JavaScript.

**[str.fn]** The rows of this table are `[str.fn.<name>]`.

| String function | Gives |
|---|---|
| `trim()`, `trimStart()`, `trimEnd()` | the string without whitespace at both ends, the start, or the end |
| `split(<sep>: String)` | `[String]`, empty pieces kept |
| `words()` | `[String]`, split on runs of whitespace, no empty words |
| `splitBefore(<test>: (Char) -> bool)` | `[String]`, cut before every `Char` the test accepts |
| `startsWith`, `endsWith`, `contains` (each `(String) -> bool`) | `bool` |
| `replace(<old>: String, <new>: String)` | every occurrence replaced |
| `slice(<a>: int, <b>: int = <count>)` | the code points from `<a>` up to, not including, `<b>` (to the end when `<b>` is left off); each bound is held to 0 ... `count` and `<b>` below `<a>` gives `""` (so a negative bound is 0, not counted from the end as in JavaScript) |
| `indexOf(<sub>: String)` | `int?`, in code points |
| `repeat(<n>: int)` | the string `<n>` times |
| `String(<cs>)`, `<cs>` a `[Char]` (no label) | a string from code points |

## Absence

- **[absent.optional]** `<T>?` holds a `<T>` or `none`. Any type may be optional, and a record field may have an optional type. A `<T>` is accepted where a `<T>?` is expected. An optional compares with `==` to a plain value (`<int?> == 3`).
- **[absent.chain-fallback]** `<a>?.<field>` is `none` when `<a>` is. `<a> ?? <fallback>` gives the fallback when `<a>` is `none`. Mixing `??` with arithmetic needs parentheses.
- **[absent.narrowing]** **An optional is opened by testing it.** After a test that rules `none` out, the name is a plain `<T>` for as long as the test holds:
  - `if <x> != none { … }`: inside, `<x>` is a `<T>`;
  - `if <x> == none { return <y> }` (or `break`, `continue`): after it, `<x>` is a `<T>`;
  - the `else` of `if <x> == none { … } else { … }` sees a `<T>`;
  - `<x> != none && <x>.<field> > 0`: the right side sees a `<T>`.

  **[absent.returning-block]** A block counts as returning when every path through it ends in `return`, `break`, `continue` or `fail(…)`. A call that never returns is not in the language.

  **[absent.narrowing-places]** This works on local names, parameters, field paths (`<r>.<field>`), **Program names**, and **map reads `<m>[<k>]`** whose map and key are such names, paths or constants (`if <r>[<k>] != none { … <r>[<k>] … }`), since nothing else can change them. A Program name — a bare identifier that reads a name declared in the Program — opens a read like the others: each is declared once and never assigned ([name.once]). It stops at the next assignment to that name or path. To test what a call returns, put it in a `let` first. **A `let` copy of a narrowed optional is not narrowed:** a copy is a new name, and its place starts untested, so `let <c> = <x>` after the test leaves `<c>` a `<T>?`, and using it where a `<T>` is wanted is refused (A048) even though the test just ran. Keep using the tested name, or write the copy as the type it holds, `let <c>: <T> = <x>` (the test has already opened `<x>`, so the copy is plain), or give a fallback, `<x> ?? <v>`.
- **[absent.unwrap]** **`unwrap` opens optionals inside an expression**, such as a lambda's body: `unwrap(<a>, <b>, (<x>, <y>) => <expr>)` gives `<expr>` with each argument opened, or `none` when any is `none`. It takes one to three optionals. `unwrap(<a>, (<x>) => <expr>, else: <v>)` gives `<v>` instead of `none`, so its result is plain. (It is a built-in; for one optional its shape is `fn unwrap<A, R>(<a>: A?, <f>: (A) -> R) -> R?`. [decide.core-builtins].)
- **[absent.no-if-let]** There is no `if let` or `guard let`. The checker refuses them, and its fix shows the test above.
- **[absent.bool-conditions]** Conditions take `bool` only.

## Failure

**[fail.syntax]** A function that can fail says so after its return type, and its caller decides what to do:

```
fn <name>(<args>) -> <T> fails            // the failure is a String message
fn <name>(<args>) -> <T> fails <E>        // the failure is an <E>: an enum, union or record you declare
```

- **[fail.fail]** `fail(<e>)` returns the failure to the caller: a `String` for plain `fails`, an `<E>` for `fails <E>`. **`fail(…)` is also an expression that never gives a value**, so it fits wherever a value of any type is expected: `let <k> = <x> ?? fail("<message>")`, or one arm of an `if` or `match` expression. A block or arm that ends in `fail(…)` needs no `return` after it.
- **[fail.try]** **`try <call>` gives the call's value, or passes its failure up.** It works only inside a function that fails with the same type, and it may mark a call anywhere an expression goes: `let <v> = try <call>`, `return try <call>`, `<f>(try <g>(<x>), try <h>(<y>))`, `<acc> += try <call>`, `-try <call>`, and a lambda body passed where the parameter's function type fails, `<xs>.map((<x>) => try <f>(<x>))`. Calls run left to right, and the first failure stops the rest.
- **[fail.data]** **A failure that carries data.** With `fails <E>`, `<E>` may be a record or a union whose cases carry what the caller needs, such as the output made before the failure:

  ```
  record <Stopped> { message: String, <partial>: [<T>] }
  fn <run>(<args>) -> <R> fails <Stopped> { … fail(<Stopped>(message: "<text>", <partial>: <so far>)) … }
  ```
- **[fail.match]** **Anywhere else, handle it with `match`.** Every case of `<E>` must be covered:

  ```
  match <call> {
    .ok(<v>) => …
    .failed(<e>) => …                      // for fails <E>: match <e> { … } to branch on its cases
  }
  ```
- **[fail.undoes-nothing]** **A failure undoes nothing.** Changes made through an `inout` parameter before the failure stay made (`inout`, above), so a caller that matches `.failed` still sees them.
- **[fail.no-conversion]** A failure of another type is not passed up by itself. `match` it and `fail` with your own type.
- **[fail.must-mark]** A call to a failing function must be marked `try` or taken apart with `match`. Using its value plainly is refused.
- **[fail.no-throw]** There is no `throw`, no `catch` and no `do`. `throw` is refused, and its fix is `fail(…)`. A trap is not a failure: nothing can catch it.
- **[fail.function-types]** A function type may fail too: `(<T>) -> <R> fails` or `(<T>) -> <R> fails <E>`. A lambda passed for it may use `fail` and `try`. Calling a function value that fails is like any failing call: `try <f>(<x>)`, or `match <f>(<x>) { .ok(<v>) => … .failed(<e>) => … }`.
- **[fail.prefer-optional]** When the reason does not matter, an optional (`<T>?`) is simpler than failing.

## Records, enums and unions

- **[rec.record]** `record <Name> { <field>: <T>, <field>: <T> = <default> }`. Make one with `<Name>(<field>: <v>, …)`. Fields with a default, and optional fields (which default to `none`), may be left out. Where the type is expected, `.(<field>: <v>, …)` works too.
- **[rec.change]** A record in a `var` can change: `<r>.<field> = <v>`, `<r>.<field> += <v>`, also through a list: `<xs>[<i>].<field> = <v>`, and into a map in a field: `<r>.<m>[<k>] = <v>` (on a `var` or an `inout` parameter). `<r>.with(<field>: <v>, <field>: <v>)` returns a copy with those fields changed.
- **[rec.equality]** `==` and `!=` compare contents, for records, lists and every other type. Records, lists and tuples may be map keys and set members.
- **[rec.enum]** `enum <Name> { <a>, <b>, <c> }`. A member is `<Name>.<a>`, or `.<a>` where the type is expected.
- **[rec.union]** `union <Name> { <a>(<field>: <T>), <b> }`, made with `.<a>(<field>: <v>)` and taken apart with `match`:

  ```
  match <u> {
    .<a>(<field>) => <expr or block>
    .<b> => <expr or block>
  }
  ```

  **[rec.pattern-binding]** A pattern binds a case's fields **by name**, in any order, and may leave some out: `.<c>(<field2>, <field1>)`. `.<c>(<field>: <local>)` binds a field under another name.

  **[rec.match-cover]** A `match` must cover every case, and `_` matches the rest. One arm may take several patterns: `.<a>, .<b> => …` or `"<x>", "<y>" => …`.
- **[rec.match-expression]** **`match` is also an expression:** `let <x> = match <v> { … }`, `return match <v> { … }`. There, each arm is an expression. In a statement `match`, an arm may be a block, and a `return` in it returns from the function.
- **[rec.match-assign]** In a statement `match`, an arm may also be one bare assignment to a `var` or a place, with `=` or a compound operator: `.one(<k>, <f>) => <out>[<k>] = <f>(<out>)`, `.b(<v>) => <t> += <v>`. It means the block `{ <assignment> }`. An arm of a `match` expression is an expression, so an assignment there is a parse error.
- **[rec.match-ends-function]** A `match` whose every arm returns ends the function: no `return` is needed after it. An arm is an expression or a block, so one that returns early is `.<a>(<field>) => { return <v> }`: `=> return <v>` is E001. `match` also works on enums, ints, `Char`s and strings. `<u> is .<a>` tests the case alone.
- **[rec.prefer-match-expression]** *(advice, `W014`.)* **When every arm of a statement `match` only assigns the same place, or only returns, write the `match` as an expression.** `match <v> { .a => { <x> = 1 } .b => { <x> = 2 } }` is `<x> = match <v> { .a => 1 .b => 2 }`, and `match <v> { .a => { return 1 } .b => { return 2 } }` is `return match <v> { .a => 1 .b => 2 }`. A `let <x>: <T>` with no value just before is `let <x>: <T> = match <v> { … }`. A compound operator every arm shares stays: `<t> += match <v> { … }`. A statement `match` stays where an arm does more than one thing, where the arms assign different places (or a place that names an arm's own binding), or where a comment sits inside an arm. `wb bench fix` writes the expression form.
- **[rec.tuple]** Tuples: `(<T>, <T>)`, made with `(<a>, <b>)`, read with `let (<a>, <b>) = <t>` (or `let (<a>, _) = <t>` to skip one) or `<t>.0`, `<t>.1`.

## Lists, maps and sets

- **[list.type]** `[<T>]`. Literal `[<a>, <b>]`; `[<T>]()` is an empty list; `<xs> + <ys>` joins two lists. `[<T> max <n>]` is a list that never holds more than `<n>` items, which some targets (a GPU, a small machine) require.
- **[list.empty-literal]** `[]` is the empty list wherever the type is known, and, where a map's type is known, the empty map: `var <xs>: [<T>] = []`, an argument, a field, a field's default.
- **[list.change]** A list in a `var` can change, and so can one at any place you could assign (`<r>.<xs>.push(<x>)`, `<m>[<k>, default: []].push(<x>)`): `push(<x>, …)`, `<xs>[<i>] = <v>`, `swapAt(<i>, <j>)`, `truncate(<n>)` (keep the first `<n>` items; nothing happens when there are fewer), and `removeFirst()` and `removeLast()`, which return the item and **trap on an empty list**, as `<xs>[0]` does. Test `count` or `first` first. There is **no removal by index**: to drop item `<i>` and keep the rest in order, join the two pieces, `<xs>.slice(0, <i>) + <xs>.slice(<i> + 1)`; where order does not matter, swap the item to the end and pop it, `<xs>.swapAt(<i>, <xs>.count - 1)` then `<xs>.removeLast()`. Draining a queue:

  ```
  while <q>.count > 0 {
    let <x> = <q>.removeFirst()
    …                                  // may push more onto <q>
  }
  ```
- **[list.index]** `<xs>[<i>]` traps when `<i>` is out of range; `<xs>.get(<i>)` returns `<T>?`. `first` and `last` are `<T>?`.

**[list.fn]** The rows of this table are `[list.fn.<name>]`.

| List function | Gives |
|---|---|
| `count` | `int` |
| `map(<f>)`, `filter(<test>)`, `flatMap(<f>)` | a new list |
| `reduce(<initial>, <f>)` | `<f>` given the running value and each item |
| `any(<test>)`, `all(<test>)`, `contains(<x>)` | `bool` |
| `find(<test>)` | `<T>?` |
| `findIndex(<test>)` | `int?` |
| `indexOf(<x>)` | `int?` |
| `slice(<a>: int, <b>: int = <count>)` | the items from `<a>` up to, not including, `<b>` (to the end when left off); bounds held as for a string's `slice` |
| `startsWith(<ys>: [<T>], <at>: int = 0)` | `bool`: whether the items from `<at>` on begin with `<ys>` (`false` past the end) |
| `lastIndexOf(<x>)` | `int?` |
| `reversed()` | a new list |
| `min()`, `max()` | `<T>?` (`none` when empty), on lists of numbers |
| `sorted(<less>: (<T>, <T>) -> bool)` | a new list, stable |
| `join(<sep>: String)` | on a list of strings |
| `indexed()` | `[(int, <T>)]` |
| `List(<n>: int, <f>: (int) -> <T>)` | `<n>` items, `<f>` given each index |

- **[map.type]** A map: `[<K>: <V>]`, literal `[<k>: <v>, …]`, empty `[<K>: <V>]()`. `[<K>: <V> max <n>]` is a map that never holds more than `<n>` entries (`[decide.capacity]`).
  - **[map.read-write]** `<m>[<k>]` returns `<V>?`, and `<m>[<k>] = <v>` sets it on a `var`.
  - **[map.functions]** `remove(<k>)`, `keys` (in insertion order), `values`, `count`, `contains(<k>)`.
  - **[map.default]** Every read is optional. **To change an entry in place, name its default:** `<m>[<k>, default: <v>]` is a place that holds the entry, set to `<v>` first if the key is missing, so `<m>[<k>, default: 0] += 1` counts and `<m>[<k>, default: <Rec>()].<field> += 1` changes one field of an entry. As a read, `<m>[<k>, default: <v>]` gives a plain `<V>`. `<m>[<k>] += <v>` is refused, with the `default:` form as the fix.
- **[set.type]** A set: `Set< <T> >`, made from any list, `Set(<xs>)`, empty `Set< <T> >()`. It has `insert(<x>)` and `remove(<x>)` on a `var`, and `contains`, `count` and `items` (in insertion order).

## Vectors

- **[vec.basics]** `vec2(<x>, <y>)`, `vec3(<x>, <y>, <z>)` and `vec4(…)`. Each has the fields `.x .y .z .w`, which `<v>[<i>]` also reads by an `int` index (trapping out of range), and `<v>.with(<field>: <f>)` as a record has and the operators `+ -` between two of the same size, `*` and `/` by an `f64`. The functions are `dot`, `length`, `normalize`, `mix(<a>, <b>, <t>)`, and `cross` on `vec3`.
- **[vec.order]** **Their order of operations is fixed**, so a vector expression gives the same bits as the same arithmetic written on its parts: `+ - * /` go component by component; `dot(<a>, <b>)` is `<a>.x * <b>.x + <a>.y * <b>.y + <a>.z * <b>.z`, added left to right; `length(<v>)` is `sqrt(dot(<v>, <v>))`; `normalize(<v>)` is `<v> / length(<v>)`; `mix(<a>, <b>, <t>)` is `<a> + (<b> - <a>) * <t>`.

## Variables and functions

- **[var.let-var]** `let` cannot be assigned again; `var` can. Locals take their type from their value. Write one when the value doesn't say: `var <xs>: [<T>] = []`. A `let` or `var` with no value is fine if every path assigns it before it is read, through every branch of an `if` or every arm of a `match`: `let <x>: <T>`.
- **[fn.declaration]** **A function declares every parameter type and its return type:** `fn <name>(<a>: <T>, <b>: <T> = <default>) -> <R> { … }`. A function that returns nothing omits `-> <R>`. `return` is required. Parameters are like `let`: copy one into a `var` to change it locally, or mark it `inout`.
- **[fn.function-param]** A parameter that takes a function is typed `(<T>, <U>) -> <R>`.
- **[fn.lambda]** A lambda is `(<a>, <b>) => <expr>` or `(<a>) => { … return <v> }`, and `() => <expr>` takes no parameters. A block lambda needs `return` when it gives a value. Passed as an argument, a lambda takes its types from the parameter. In a local `let`, write its types: `let <f> = (<a>: <T>) -> <R> => <expr>`. A lambda may read the variables around it but never assign them: return a new value instead, or pass an `inout` parameter to a named function. A function can be passed and kept in a local `let`, but not stored in a record or list, or returned.
- **[fn.recursion]** Recursion is allowed.
- **[fn.if]** `if <c> { … } else if <c> { … } else { … }` (no parentheses needed) also works as an expression: `let <x> = if <c> { <a> } else { <b> }`.
- **[loop.forms]** Loops:
  - `for <x> in <xs>`;
  - `for _ in 0 ..< <n>` when the index is not used (an unused loop name is not an error either);
  - **[loop.range]** `for <i> in 0 ..< <n>`, a range where `..<` leaves the end out (it binds looser than arithmetic: `0 ..< <n> + 1` runs to `<n>`), so `<i>` runs from 0 to `<n>` - 1, and either bound may be any `int` expression;
  - `for (<i>, <x>) in <xs>.indexed()`, `for (<k>, <v>) in <m>`, and `for (<a>, <b>) in <a list of tuples>`;
  - `while <c>`, `break`, `continue`.

  **[loop.no-bare-range]** There is no `..` without `<`.
- **[var.logic]** `&&`, `||` and `!` take `bool`.

## Generic functions

A function may take **type parameters**, written after its name, for a function that works the same on any type:

```
fn <name><T>(<xs>: [<T>], <test>: (<T>) -> bool) -> <T>? { … }
fn <name><K, V>(<m>: [<K>: <V>], <f>: (<V>) -> <V>) -> [<K>: <V>] { … }
```

- **[gen.inference]** **A call never names the types:** they come from the arguments, and from the place for an argument such as `[]` or `none`. A call whose types its arguments don't settle is refused.
- **[gen.opaque]** **Inside, a `<T>` can only be moved and compared for equality:** copied, passed, returned, stored in a list, map, set, optional, tuple or record field of type `<T>`, and compared with `==` and `!=`. Nothing else: no arithmetic, no `<`, no fields. For more, take a function as a parameter, as `sorted` takes `<less>`: `fn <least><T>(<xs>: [<T>], <less>: (<T>, <T>) -> bool) -> <T>?`.
- **[gen.functions-only]** Only functions are generic: records, unions and aliases are not. (Two exceptions. In defining a language: a union used as a builder's field may have a case that uses a `<T>` its own fields fix together; [MODULES.md](MODULES.md) says how, in `[case.type-var]`. In the kit: the `view` package declares the one generic record, `record Value<T> { value: T }`, what a Control with `to:` plays ([VIEWS.md](VIEWS.md) `[control.to]`); a writer names it `Value<f64>`, and `Value(value: <v>)` takes its `T` from `<v>`. A record that declares a type parameter anywhere else is refused, A089.)
- **[gen.monomorphic]** Each type a function is called with gets its own copy, so a generic function costs nothing at run time.

## Coming from JavaScript

**[js.table]**

| JavaScript | Bench |
|---|---|
| `const x = …` | `let <x> = …` in a function; at the top level, `let <x>: <T> = …` with its type (`[lines.constants]`) |
| `x ? a : b` | `if <x> { <a> } else { <b> }` |
| `Math.max(a, b)`, `Math.sqrt(x)` | `max(<a>, <b>)`, `sqrt(<x>)` (no `Math.`) |
| `Math.round(x)` | `roundHalfUp(<x>)` |
| `Math.pow(a, b)`, `a ** b` | `pow(<a>, <b>)` or `<a> ** <b>` |
| `Infinity`, `NaN`, `Number.isFinite(x)` | `inf`, `nan`, `<x>.isFinite` |
| `Number(s)`, `parseFloat(s)` | `<s>.trim().toF64()`, an optional (`toF64` doesn't trim; `""` is `none` where `Number` gives 0, so write `if <t> == "" { 0.0 } else { <t>.toF64() ?? nan }` where the source relies on it; hex and `Infinity` are `none` too: mark DIFFERS) |
| `arr.findIndex(f)`, `s.slice(1)` | `<xs>.findIndex(<f>)`, `<s>.slice(1)` |
| `x.toFixed(2)` | `"{<x>:.2}"` (the same digits) |
| `arr.length`, `str.length` | `<xs>.count`; `<s>.chars.count` or `<s>.units.count` |
| `arr.shift()`, `arr.pop()` | `<xs>.removeFirst()`, `<xs>.removeLast()` (trap when empty) |
| `arr.forEach(f)` | `for <x> in <xs>` |
| `arr.sort(cmp)` | `<xs>.sorted(<less>)` (returns a new list) |
| `===`, `!==` | `==`, `!=` (compare contents) |
| `null`, `undefined` | `none` |
| `{ ...obj, f: v }` | `<r>.with(<f>: <v>)` |
| `new Map()`, `new Set()` | `[<K>: <V>]()`, `Set< <T> >()` |
| `throw new Error(m)` | `fail(<m>)`, in a function marked `fails` |
| `try { … } catch (e) { … }` | `try <call>` to pass a failure up, or `match <call> { .ok(…) … .failed(…) … }` |
| `new Map(m)`, `[...arr]`, `{ ...obj }` (a copy) | `let <copy> = <m>`: assignment copies |
| `for (let i = a; i < b; i++)` | `for <i> in <a> ..< <b>`; other steps: `while` |
| `Math.min(...xs)` | `<xs>.min()` |
| `0xff`, `"\r"` | the same |
| `n.toLocaleString()` (thousands) | `"{<n>:,}"` |
| `arr.length = n` (truncate) | `<xs>.truncate(<n>)` |
| `m.set(k, (m.get(k) ?? 0) + 1)` | `<m>[<k>, default: 0] += 1` |
| a closure that assigns an outer variable | a named function with an `inout` parameter |
| `s.toLowerCase()`, `s.toUpperCase()` | `use text { lower, upper }`: `lower(<s>)`, `upper(<s>)` — the simple mapping, one code point to one: a mapping to more than one code point (`İ`, `ß`) leaves the code point alone, and the final sigma is not context-sensitive; the package's README lists the differences |
| regular expressions | string functions, or a loop over `<s>.chars` |

## Not in the language

**[none.list]** Classes, methods, `this`, references, `null`, `undefined`, exceptions (`throw`, `catch`), inheritance, overloading, implicit conversions, truthiness, regular expressions, mutable globals, `async`, threads, the clock and random numbers (both are passed in), generic records and unions (the kit `view` package's `Value<T>` aside, `[gen.functions-only]`), and constraints on a type parameter (traits, interfaces, protocols).

## Settled

Each rule below makes explicit what an implementer would otherwise guess.

### Lexing and layout

- **[settle.lex-brackets]** Newlines are not statement ends inside `( )`, `[ ]`, and the braces of a `record`, `enum` or `union` declaration and of a `use` list: a closing bracket may start a line and a last item needs no trailing comma. Newlines end statements inside blocks and `match` bodies, including a block nested in parentheses (a block lambda in a call).
- **[settle.lex-continuation]** A line ending in `?` as a type suffix (`let <x>: <T>?`) does not continue. An operator at the start of the next line (`&&`, `+`) is not a continuation: it starts a new statement and is refused, with the tip to end the previous line with the operator. `else` must follow `}` on the same line. `return` with its value starting on the next line returns nothing; a value starts on the same line.
- **[settle.lex-arms]** `match` arms are separated by newlines, never commas; a comma only separates the patterns of one arm. A line in a `match` body that starts with `.` is a new arm when its pattern (`.<case>` with optional parenthesized binders) is followed by `=>` or `,`; otherwise it continues a chain.
- **[settle.patterns]** A pattern is one of: a union case with binders, an enum member, an `int`, `Char` or string literal, `_`, or `.ok` and `.failed` on a failing call. Patterns do not nest, and there are no guards, tuple patterns or ranges. `.ok` on a call that returns nothing has no binder. A binder may be `_`.
- **[settle.lex-numbers]** Number literals have no underscores. A float literal has digits on both sides of the `.` and, like one with an exponent, fits only `f64` and `f32` places. After a `.`, digits are a tuple index, never a float: `<t>.0.1` is `<t>.0` then `.1`. A leading `-` is folded into the literal before its range is checked, so `-2147483648` is an `int`. A literal that does not fit its place, or `int` where it has none, is refused when checked, never a trap.
- **[settle.lex-misc]** Identifiers are `[A-Za-z_][A-Za-z0-9_]*`, and `_` alone is the wildcard. A line ends with `\n` or `\r\n`. There are no block comments. A `///` not directly before a declaration is an ordinary comment. A string literal does not span lines (use `\n`). A `>>` closing nested type arguments is two closings: `Set<Set<int>>`. `&` marks `inout` only at the start of an argument. In a string, a `:` at bracket depth 0 inside the braces starts the format; inside any bracket it belongs to the expression.
- **[settle.parse-forms]** A `(` in an expression is a lambda when the matching `)` is followed by `=>` or `->`, and a tuple or a parenthesized expression otherwise; a lambda's body extends as far right as it can. `[<type>]()`, `[<type>: <type>]()` and `Set<<type>>()` are empty-collection constructors; `Set` and `List` are not values.
- **[settle.keywords]** The reserved words are `bench use as pub fn let var type record enum union if else match for in while break continue return try fail fails inout is none true false core` and the refused `throw catch do guard`. `max` (in `[<T> max <n>]`), `default` and `else` (as argument labels) are words only in those places. The built-in type names (`int`, `f64`, `String`, `Char`, `Bytes`, `Set`, `vec2` …) cannot be redeclared. `core` qualifies the prelude and cannot be declared. After a `.`, a keyword is a field name (`[lines.keyword-fields]`).

- **[settle.parser-choices]** Parser choices:
  - `bench 1` is the first token, on line 1: no comment or blank line before it.
  - A `///` block reaches the declaration through `//` lines between them, but not through a blank line.
  - Fields of a `record` (and of a `builder`) and cases of an `enum` or `union` are separated by commas, which may be followed by a newline or not: a newline alone does not separate them (E001, "expected `}`").
  - In a string, a lone `}` is refused, as a lone `{` would open braces: write `\}` and `\{`.
  - A leading `-` folds into a number literal only when no `.`, `?.`, `[`, `(` or `**` follows, so `-2.abs()` is `-(2.abs())`. A unary minus on any `**` base is refused, `-<x> ** 2` as well as `-2 ** 2`.
  - `try` binds as a prefix, tighter than `**`: `try <f>() ** 2` is `(try <f>()) ** 2`.
  - A pattern may be qualified (`<pkg>.<Enum>.<member>`) and may be a negative integer (`-1`); `true`, `false` and `none` are not patterns (test with `if`).
  - In a function type, `fails <E>` takes `<E>` only when a type starts on the same line.
  - `[<T>]` directly followed by `()` is always an empty-collection constructor.
  - `<T>??` parses as a nested optional, which the checker refuses (`[decide.no-nested-optional]`).

### Names and imports

- **[settle.namespace]** Types, functions and constants share one namespace in a file, so a record and a function cannot both be called `<Name>`; `use`s come first, before any other declaration. A quoted string in a `use` is a file (it ends in `.bench`); a bare name is a package. `use "<file>.bench"` with no braces is allowed like the package form, and its qualifier is the file's name without `.bench`. A local variable shadows a qualifier of the same name. An unused clash is not an error: only a use of the name is.
- **[settle.properties]** The computed members written without parentheses in this spec are properties: `count`, `first`, `last`, `keys`, `values`, `items`, `chars`, `units`, `utf8`, `code`, `isSpace`, `isDigit`, `isNan`, `isFinite`, `x y z w`, and a tuple's `0`, `1`. `<xs>.count()` is refused. A function you write is always called with parentheses. `keys`, `values` and `items` give lists.
- **[settle.aliases]** An alias names the same type, not a new one. An alias that contains itself is refused. A cycle through records and unions is allowed when at least one step passes through a list, a map, an optional or a union case; a record that contains itself directly is refused.
- **[settle.constant-order]** Constants (`[lines.constants]`) are computed in dependency order, through the functions they call; a cycle is refused; a constant may not call a failing function.
- **[settle.construct]** A record or union case is made with labels, in any order, each at most once, and `<Union>.<case>(…)` is allowed as `<Enum>.<member>` is. A function you write takes its arguments by position only; a label on one is refused.

### Evaluation

- **[settle.short-circuit]** `&&`, `||` and `??` evaluate the right side only when the left does not decide it, and an `if` or `match` expression evaluates only the arm it picks. This is what lets `[absent.narrowing]` and `<x> ?? fail(…)` work.
- **[settle.compound]** `<place> <op>= <v>` means `<place> = <place> <op> <v>` with the place evaluated once, for any type that has the operator (`+=` joins lists and strings and adds vectors). Only `+= -= *= /= %=` exist.
- **[settle.branch-values]** In an `if` or `match` expression, each branch holds exactly one expression, and an `if` expression needs its `else`.
- **[settle.definite]** A `let` with no value is assigned exactly once on every path, and an assignment inside a loop body to a name declared outside it does not count as one. A function that returns a value must end on a returning path (`[absent.returning-block]`); a `while`, even `while true`, never ends a path.
- **[settle.for]** `for` evaluates its list, map or range bounds once, before the first pass, and loops over that copy, so changing the list inside the loop does not change the pass. The loop's names are `let`s. A range with its start at or past its end runs zero times, and `..<` is a range only in a `for`.
- **[settle.collections]** A map keeps keys in insertion order; changing an existing key keeps its place; removing a key and adding it again puts it last. A set orders items the same way. `==` on maps and sets ignores order; on lists and tuples it does not. `remove`, `insert`, `push`, `swapAt` and `truncate` return nothing. The changing functions that `[inout.call-on-value]` calls an exception are exactly those this spec names: `push`, `swapAt`, `truncate`, `removeFirst`, `removeLast`, `insert`, `remove`.
- **[settle.failure-types]** A function that cannot fail fits a function type that may fail; the other way is refused; `fails <E>` types must match exactly.
- **[settle.narrowing-ends]** A narrowing ends at an assignment to the name or path or to a place that contains it (not to a part of it, `[decide.narrowing-parts]`), at a pass of that place `inout` or a changing call on it, and, for a map read, at any change to the map or its key. A loop whose body does any of these drops the narrowing from the loop's start.

### Numbers and text

- **[settle.int-edges]** `%` by zero on integers traps as division by zero does. A result that does not fit its type traps, so `int`'s lowest value `/ -1`, `abs` of it, and unary `-` of a non-zero unsigned all trap. `>>` on a signed type keeps the sign and on an unsigned type fills with zero; `~` flips the bits within the type's width. The exponent of an integer `**` has the base's type.
- **[settle.float-edges]** Float `/` and `%` by zero follow IEEE (`inf`, `nan`). `**` on floats is `pow`. On `f32`, every operation rounds its result to `f32`, and `{<x>}` prints the shortest decimal that reads back as the same `f32`. `floor`, `ceil`, `trunc` and the rounding functions give the float type they were given. `sign` gives `-1.0`, `1.0`, a zero with its input's sign, or `nan`. No backend may fuse a multiply and an add: `[num.math-bits]` and `[vec.order]` mean exactly the stated operations. `-<float literal>` of zero is negative zero.
- **[settle.compare-example]** Operands of different numeric types are never compared, whatever their widths, signs or sizes (`[num.compare-types]`): `-1 < <u32>` and `<f64> == <f32>` are refused until one side is converted. Operands of any other operator never mix either.
- **[settle.vec-edges]** `dot` on `vec2` and `vec4` is the same sum over two or four terms; `normalize` of a zero vector gives `nan` components.
- **[settle.print-word]** "Print" in this spec means converting a value to text in an interpolation.
- **[settle.inference-basic]** A generic call matches an argument's structure first, then widens: an `int?` argument for `<A>?` gives `<A>` = `int`, and a plain `int` there also gives `int`. A call's result place does not settle a type parameter: only arguments do.

## Decided

Rulings on gaps and loose rules; where one changes a sentence above, that sentence says so.

### Operators and layout

- **[decide.precedence]** Operators bind in this order, tightest first. Comparison and range are not associative: `<a> < <b> < <c>` is refused.

  | Level | Operators |
  |---|---|
  | 1 | postfix: `.` `?.` call `[ ]` |
  | 2 | prefix: unary `-`, `!`, `~`, `try` |
  | 3 | `**` (right-associative) |
  | 4 | `<<` `>>` |
  | 5 | `*` `/` `%` `*%` `&` |
  | 6 | `+` `-` `+%` `-%` `+\|` `-\|` `\|` `^` |
  | 7 | `??` (right-associative; arithmetic operands are refused unparenthesized) |
  | 8 | `..<` |
  | 9 | `==` `!=` `<` `<=` `>` `>=` `is` |
  | 10 | `&&` |
  | 11 | `\|\|` |

  `+%`, `-%`, `*%`, `+|` and `-|` sit at their base operator's level. A unary minus directly on a `**` base (`-2 ** 2`) is refused, with the tip to write `-(2 ** 2)` or `(-2) ** 2`; `2 ** -1` is fine. `try` covers the postfix expression to its right, up to the next binary operator: `try <f>(<x>) + 1` is `(try <f>(<x>)) + 1`.
- **[decide.shift]** A shift count is an `int`, masked to the type's width (a count of 33 on a 32-bit type shifts by 1; a negative count is masked the same way). A shift never traps, and bits shifted out are lost.

### The core

- **[decide.core-builtins]** The core is a built-in table of functions, and a core function may be overloaded by its first argument's type (`contains`, `count`, `slice`, `indexOf`, `abs`, `min`, `max` …). Your code cannot declare overloads, so `[call.no-overloading]` holds for it. A declaration or import of yours shadows a core name for every type (`[lines.core-prelude]`). A core function is passed by name only where the place fixes which type is meant (`<xs>.map(abs)` with `<xs>` known to be `[f64]`). `unwrap` is a core function taking one to three optionals and an optional `else:` label.
- **[decide.core-signatures]** The higher-order functions, exactly:

  | Function | Signature |
  |---|---|
  | `map` | `map<T, R>(<xs>: [T], <f>: (T) -> R) -> [R]` |
  | `filter` | `filter<T>(<xs>: [T], <test>: (T) -> bool) -> [T]` |
  | `flatMap` | `flatMap<T, R>(<xs>: [T], <f>: (T) -> [R]) -> [R]` |
  | `reduce` | `reduce<T, R>(<xs>: [T], <initial>: R, <f>: (R, T) -> R) -> R` |
  | `sorted` | `sorted<T>(<xs>: [T], <less>: (T, T) -> bool) -> [T]` |
  | `any`, `all` | `any<T>(<xs>: [T], <test>: (T) -> bool) -> bool` |
  | `find` | `find<T>(<xs>: [T], <test>: (T) -> bool) -> T?` |
  | `findIndex` | `findIndex<T>(<xs>: [T], <test>: (T) -> bool) -> int?` |
  | `List` | `List<T>(<n>: int, <f>: (int) -> T) -> [T]` |
  | `Set` | `Set<T>(<xs>: [T]) -> Set<T>` |
  | `Bytes` | `Bytes(<xs>: [u8]) -> Bytes`, and `Bytes(count: <n>) -> Bytes` (`<n>` zero bytes, none for a negative `<n>`) |

  `Bytes` takes every list function as a `[u8]` does (`count`, `<b>[<i>]`, `get`, `first`, `slice`, `+`, `map`, `for` …); `slice`, `reversed`, `filter`, `sorted` and `+` give `Bytes`.
- **[decide.failing-lambdas]** `map`, `filter`, `flatMap`, `reduce`, `any`, `all`, `find`, `findIndex`, `sorted`, `List` and `unwrap` accept a lambda that fails. The call then fails with the lambda's failure type and must be marked `try` or taken apart with `match`; the lambdas in one call must fail with one type. A function of yours that takes a function gets no such freedom: its parameter type says `fails` or it does not.
- **[decide.sort]** `sorted` is a top-down stable merge sort: split at `count / 2` (integer division), sort each half, and merge, taking from the right half only when `<less>(<right>, <left>)` is true. A comparator that is not a strict ordering still gives this algorithm's answer on every backend.
- **[decide.math]** Bench's own `exp`, `log`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan2`, `cbrt`, `pow` and `hypot` are an fdlibm-style port. The `f32` versions compute in `f64` and round once.

### Types

- **[decide.no-nested-optional]** An optional never nests: `<T>??` is refused, with a tip. So is anything that would make one: `<xs>.first` on `[<T>?]`, `<m>[<k>]` on `[<K>: <V>?]`, `<a>?.<f>` where `<f>` is optional, an `unwrap` whose function gives an optional, and a generic call that would infer `T?` at `T = <U>?`. A list or map may hold optionals (`[<T>?]`); only the reads that would nest are refused. (`<m>[<k>, default: <v>]` gives a plain `<V>`.)
- **[decide.capacity]** `[<T> max <n>]`: `<n>` is a literal or a constant. A `push`, or a `+` that makes the list longer than its max, traps `capacity`; `<xs> + <ys>` has the max of `<xs>`. A `[<T> max <n>]` fits where a `[<T>]` or `[<T> max <m>]` with `<m>` at least `<n>` is expected. A `[<T>]` never fits where a `[<T> max <n>]` is expected. **An `inout` argument has the parameter's `max` exactly**, at every depth, none matching only none: the callee stores into the caller's place under the parameter's type, so any other `max` is refused. **A map's `max` is the same**: `[<K>: <V> max <n>]` traps `capacity` when a store, a `default:` place or an `inout` argument would add a key to a map that holds `<n>` (before its cell is counted); a store over a key it has, and a key added after a `remove`, are fine. It fits and does not fit places as a list's `max` does, a literal with more than `<n>` entries is refused, and a data file or a stored value with more is not a value of the type.
- **[decide.neg-exponent]** An integer `**` with a negative exponent computed at run time traps `negative-exponent`. A negative literal exponent is refused when checked.
- **[decide.equality-keys]** Map keys, set members, `contains`, `indexOf`, `lastIndexOf` and `Set(<xs>)` compare as SameValueZero: `nan` equals `nan`, and `-0` equals `0`, inside a record, list or tuple as well. `==` stays IEEE.
- **[decide.interpolation-types]** `{<x>}` takes numbers, `String`, `Char` (the character), `bool` (`true`, `false`) and enum members (the member's name). Any other type is refused, with a tip.
- **[decide.inference]** Generic inference runs in two phases. First the non-lambda arguments, left to right; literals wait, and `[]` and `none` take their type from the parameter. Then the lambdas, whose parameter types are now known and whose bodies fix `R`. Last, a literal still unsettled defaults (`int`, or `f64` for a float literal). An `if` or `match` expression with no declared type, and a list literal with no known type, unify through their typed members: a literal takes the type of a typed sibling, and a float literal among integer literals makes them all `f64` (`[1, 2.5]` is `[f64]`); with no typed member, the defaults apply. Two different types are refused.
- **[decide.inference-arguments]** The float-literal rule in `[decide.inference]` covers call arguments as well: with no typed argument, a float literal among integer literals makes them all `f64`. So `min(1, 2.5)` is `f64`, and `sqrt(2)` picks the `f64` overload.
- **[decide.try-needs-failure]** `try` on a call that cannot fail is refused, with an edit that removes it. A `try` that can never pass anything up misleads the reader.
- **[decide.count-is-a-property]** `count` is a property only (`[settle.properties]`). Its `[list.fn.count]` row describes the property, and `<xs>.count()` is refused with an edit.
- **[decide.polymorphic-recursion]** A generic function may not call itself, directly or through other generic functions, at a type that grows: `fn f<T>(x: T) { f([x]) }` is refused, because `[gen.monomorphic]` makes one copy per type and this would make copies without end. Passing on its own type parameters (in any order) or a type with no type parameter in it (`f(1)`) is fine.
- **[decide.literal-operands]** An integer literal takes a float place in arithmetic as it does everywhere (`[num.literal-place]`): `<f> * 2`, `2 * <f>` and `4.sqrt()` are `f64` when the other operand or the receiver settles the type. A literal receiver follows the first argument of the plain call: `5.min(2.5)` is `min(5, 2.5)`, `f64`. Two typed operands never convert (`<f> * <n>` with an `int` `<n>` is refused).
- **[decide.reduce-literal]** In `reduce`, a literal `<initial>` waits like any literal (`[decide.inference]`) and settles from the lambda's result: `<xs>.reduce(0, (a, b) => a + b)` on `[f64]` is an `f64`. The place the call stands in never settles it.
- **[decide.failing-function-values]** `[decide.failing-lambdas]` covers a function value as much as lambda syntax: a named function that fails may be passed to `map`, `filter`, `flatMap`, `reduce`, `any`, `all`, `find`, `findIndex`, `sorted`, `List` and `unwrap`, and the call fails with its failure type. A parameter of your own function that takes a function still says `fails` or does not.
- **[decide.bytes-lists]** `Bytes` takes every list function as a `[u8]` does, `min` and `max` included. `[u8] == Bytes` compares. `max` is capacity, not identity, for `==`: `[<T>] == [<T> max <n>]` compares, and so do two maps.
- **[decide.bytes-accessors]** The core reads and writes numbers in a `Bytes`, a byte offset `<at>` from its start: `<b>.u16le(<at>)`, `u32le`, `i32le` (an `int`), `f32le` and `f64le`, and the same with `be` for big-endian, give `u16`, `u32`, `int`, `f32` and `f64`. On a `var` or `inout` place, `<b>.setU16le(<at>, <v>)` and the rest (`setU32le`, `setI32le`, `setF32le`, `setF64le`, each with `be`) write them, and a single byte is written as an element of a `[u8]` is: `<b>[<i>] = <v>`. `<b>.fill(<v>: u8, <from>: int = 0, <to>: int? = none)` sets the bytes from `<from>` up to, not including, `<to>` (the end when `<to>` is left off or `none`), and `<b>.copy(from: <src>, at: <i>)` (the labels are written; `at` defaults to 0) copies all of `<src>` in at `<i>`. A read or write that does not lie wholly inside the bytes, a `fill` range outside `0...count` or reversed, and a `copy` that does not fit trap `index` at the call, before anything changes. None of them makes bytes, so none charges a cell; the floats read and write their IEEE bits, and a NaN keeps its bits. Of the higher-order list functions the IR (and so the LIR and wasm) takes `filter` and `sorted` on a `Bytes` only: that gap is open. `[u8] == Bytes` compares on every engine, at any depth and under an optional, a map's keys and a set's members included.
- **[decide.type-param-names]** A type parameter may not be named like a built-in type (`fn f<int>`), as `[settle.keywords]` says of a declaration.
- **[decide.inout-no-default]** An `inout` parameter has no default: there is no value to bind at a call that omits it, and the caller owes a place.
- **[decide.expression-statements]** An expression statement must be a call, or a `try` of one (`[decide.discard]`). `<x> + 1` or `<x>` alone is refused, with an edit that removes the line unless the expression holds a call (removing it would drop the call's effects: a tip only).
- **[decide.map-read-changing-call]** A changing call on a map read, `<m>[<k>].push(2)`, needs `default:` as `&<m>[<k>]` does (`[decide.inout-places]`): the read is a copy, so the change would be lost.
- **[decide.map-duplicate-keys]** The same constant key twice in a map literal (`["a": 1, "a": 2]`) is refused; constants here are literals and enum members.
- **[decide.narrowing-through-elements]** A list element is no narrowing place (`[absent.narrowing-places]`), so a field read through an optional element, `<xs>[0].<f>`, is refused as well, with the tip to put the element in a `let` first.
- **[decide.fix-its]** Every refusal with an obvious fix carries a machine-applicable edit (`wb_base::Edit`: a byte range and its replacement), and applying the edits clears the finding. The checker has them for a missing or stray `&`, `<xs>.count()`, a function used as a property (`<xs>.reversed` gets `()`), `try` on a call that cannot fail, an expression statement, and a comparison across number types (one side converted, `[num.compare-types]`: a trusted edit when the conversion is exact, a suggestion when it may trap).
- **[decide.too-big]** **An expression or nesting too big to check is refused, and the fix is to break it up,** as Swift does with an expression too complex to type-check. A file's tree is never more than 150 levels deep. Nesting counts toward that limit, and so does every link of a chain the parser builds as a loop: each operator in `a + b + c + …`, each `.name`, call or index in a postfix chain, each `??`, each `?` after a type, each `else if`. Past the limit the parser reports E021 at the expression with the tip "Break this into smaller pieces with `let`." So every later pass (checker, interpreter, lowering, the page core) may recurse over the tree without a stack overflow.
- **[decide.inout-copies]** `[inout.lifetime]` is about the caller's place, not the value: storing or returning an `inout` parameter's value copies it (`[values.copy]`), so `let <c> = <p>` and `return <p>` are fine. What cannot outlive the call is the place itself: no lambda assigns it (`[decide.capture]`) and no function type carries `inout` (`[inout.no-function-type]`).
- **[decide.changing-call-reads]** A changing function the core brings, called on a `var` (`[inout.call-on-value]`), reads its other arguments before it changes the receiver, so they may read it: `<xs>.push(<xs>.count)` and `<xs>.push(<xs>[0])` are fine. A call to your own function keeps `[inout.one-place]`: `<f>(&<xs>, <xs>.count)` is refused. A map entry that `default:` makes is part of the change, so `<m>[<k>, default: []].push(<m>.count)` reads the map before the entry is added.
- **[decide.narrowing-parts]** A change to a part of a narrowed place does not end the narrowing, because changing a part cannot make the whole `none`: `if <r> != none { <r>.<f> = 1; <r>.<f> = 2; return <r>.<f> }` is fine, and so is `<xs>[0] = 1` on a narrowed `<r>.<xs>`. A change to the place itself, to a place that contains it, or to a map key it reads still ends it (`[settle.narrowing-ends]`). Assigning a non-optional value does not narrow: after `<r>.<o> = 5`, `<r>.<o>` is still tested before use.

### Numbers and text

- **[decide.conversions]** `f32(<f64>)` and `f32(<int>)` round once, to nearest even. An integer literal in a float place must be exact (`16777217` as an `f32` is refused). `Char(<n>)` gives `Char?`: `none` for a surrogate or a value past U+10FFFF. `<s>.toF64()` accepts an optional sign, then decimal digits with an optional fraction and exponent, or `inf` or `nan`. The digits may be bare on either side of the point (`.5`, `1.`, `-.5`, `1.e3` parse; a lone `.` and `.e5` do not), as in every mainstream string-to-number function. No whitespace, hex or empty string. `<s>.toInt()` accepts an optional `-` and decimal digits, and gives `none` when the value does not fit an `int`.
- **[decide.counts]** A negative count clamps to 0 in `List`, `repeat`, `truncate` and `startsWith`'s `<at>`, as `slice`'s bounds do.
- **[decide.string-edges]** By code points: `<s>.indexOf("")` is 0, `<s>.contains("")` and `<s>.startsWith("")` are true, `<s>.replace("", <x>)` is `<s>`, `<s>.split("")` gives each code point as a `String` (`[]` for `""`), `"".split(",")` is `[""]`, and `<s>.splitBefore(<test>)` never gives a leading empty piece (`""` gives `[""]`).
- **[decide.whitespace]** `isSpace`, `trim`, `trimStart`, `trimEnd` and `words` use JavaScript's `trim` set (U+0009 to U+000D, U+0020, U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF). `isDigit` is ASCII `0` to `9`.
- **[decide.vectors]** Also allowed: `<f64> * <v>`, unary `-<v>`, and `<v>.<x> = …` on a `var` or `inout` place; `mix(<a>, <b>, <t>)` also works on two floats of one type (`<a> + (<b> - <a>) * <t>`). Vectors here are `f64` only; `[decide.vectors-f32]` adds the `f32` ones.
- **[decide.vectors-f32]** `vec2f`, `vec3f` and `vec4f` are vectors of `f32`. They have everything `[vec.basics]`, `[vec.order]` and `[decide.vectors]` give `vec2` to `vec4`, with `f32` in place of `f64`: `vec2f(<x>, <y>)` takes `f32`s, `*` and `/` take an `f32`, `dot` and `length` give an `f32`, and every component operation rounds to `f32` (`[settle.float-edges]`). The two kinds never mix (`[num.no-mix]`): `vec3f(<v>)` of a `vec3` rounds each component once, to nearest even, and `vec3(<w>)` of a `vec3f` is exact. A GPU has no `f64`, so these are the vectors a `gpu` lambda can hold. It adds three rows to `[types.table]`.
- **[decide.int-pow]** An integer `**` gives the exact power: `<b> ** 0` is 1 (`0 ** 0` included), and it traps `overflow` exactly when that exact power does not fit the type, whatever a step on the way to it would hold. So every backend agrees, however it computes the power.
- **[decide.trap-names]** The stops `[guarantee.runs]` lists are named, as a host shows them: `index`, `overflow`, `division-by-zero` (`/` and `%`), `conversion`, `capacity`, `negative-exponent`, `steps`, `depth` and `cells`. Modules add two (MODULES.md): `name-type` (`[decide.value-write]`) and `unset`, a required builder field read before its step was called, past what the checker sees (`[decide.partial-builder]`). The engines that compile a program (the LIR's interpreter, wasm in the page and in `wb`, and C) add `memory`: the run's linear memory reached the host's memory limit (on an ESP32-C3, the chip's one block), reported at the operation that needed the memory (a `push`, a `+`, a list or string made); the one allocation with no operation of its own, a drop's bookkeeping, reports the latest operation that allocated before it (the drops that end a function report the statement that returns); a value the host writes into a resident session that does not fit is reported at the hook's declaration. The tree walker and the IR interpreter have no memory model and never raise it, so it is the one trap that does not count alike on every backend (`[decide.budgets]`; ruling: `project/2026-12-10-target-profiles-design.md`, decision 6). There are no others: a stop that is none of these is a bug in the kit, not a trap.
- **[decide.budgets]** The budgets in `[guarantee.runs]` count alike on every backend, so a run that stops on one stops at the same place on all. The host sets each limit and when the counts start over; the language fixes what is counted. **The default every call gets — the figures a Program can plan around — is 10,000,000 steps, 10,000,000 cells and a call depth of 372** (`bench_rt::Budget::default`; `wb bench run` prints the same three). How far those steps go depends on the engine (`scripts/interp-speed/` measures them); **a Program on a `.frame` clock meets its frame's wall time before it meets the step count**, so long work over a big value belongs in slices across steps, not in one call that spends the budget. The new map keys one place adds (`<m>[<a>, default: …][<b>, default: …]`) are charged together, once the place is walked.
  - **steps:** one for each pass of a `for` or `while` body, charged as the pass begins (after a `while`'s test), and one for each call of a function you declared or of a lambda, charged as the function is entered, after its arguments and defaults are evaluated. A lambda that a core function calls (`map`, `sorted`, …) is charged like any other; the core function's own work is not.
  - **depth:** the calls of your functions and lambdas in progress. A call that would pass the limit stops at the call. Core functions do not count.
  - **cells:** what values gain, when an operation makes them: one cell per item of a list, per 16 bytes of `Bytes` (rounded up, for the bytes the operation makes: `Bytes(<xs>)`, `Bytes(count:)`, `slice`, `reversed`, `filter`, `sorted`, `.utf8`, and a `+` or `push` for the bytes it adds), entry of a map, member of a set, and code point of a string. An operation that makes a new collection or string charges everything in it that is new (`map`, `slice`, `chars`, `keys`, interpolation, each piece of a `split`); `+`, `+=`, `push`, `insert` and storing a new map key charge only what they add. Literals, copies and assignment charge nothing, and changing a copy charges only what the change adds. Cells count what was made, not what is still held, so the count never goes down.

### Flow and scope

- **[decide.narrowing-forms]** A condition narrows by `<x> != none`, `none != <x>`, `<x> == none` and `none == <x>`, through parentheses, `!`, `&&` and `||`: the true branch of `&&` has both sides' narrowing, and the false branch of `||` has both sides' negations, so `if <x> == none || <y> == none { return … }` opens both afterward. An `else if` chain sees the negation of every earlier condition, and the body of `while <c>` sees `<c>` true.
- **[decide.capture]** A lambda captures the variables it reads as copies taken when it is created. In a call, a lambda's captured variables count as reads of those places for `[inout.one-place]`.
- **[decide.optional-chain]** `?.` short-circuits the whole chain after it, as in JavaScript, and may be followed by properties and calls (`<a>?.count`, `<a>?.<f>()`). The result is `<R>?` for the last member's type `<R>`, and is refused when `<R>` is optional.
- **[decide.optional-chain-change]** A call that changes its receiver (`push`, `removeLast`, `removeFirst`, `insert`, `remove`, `swapAt`, `truncate`, and every other core function that changes its first argument in place) is refused anywhere in a `?.` chain, as `<o>?.<xs>.push(1)` is (`A026`): the change would land on a copy of the opened optional and be lost. Test the optional first (`if <o> != none { <o>.push(1) }`, per `[decide.narrowing-forms]`), then change it inside. Reads in a chain (`<o>?.count`, `<o>?.reversed()`) are unaffected.
- **[decide.assign-order]** In `<place> = <v>` and `<place> <op>= <v>`, the place's index and key expressions run first, then `<v>`, then the bounds check and the store; a compound reads the old value after `<v>` has run.
- **[decide.trap-span]** A trap is reported at the expression that stopped. For a place's walk (an index out of range, a cell for a map key the place adds), that is the place as written (`<xs>[<i>]`, `<m>[<k>, default: <d>]`), not the whole statement. Inside a core function, it is the call of that function.
- **[decide.map-default-compound]** In `<m>[<k>, default: <d>] <op>= <v>`, a missing key's default is the old value, and the key is added by the store, after the arithmetic: if the arithmetic traps, no key was added and no cell is charged. A changing call (`push`) through the place adds the key before the call; an `inout` argument through it adds the key when that argument runs, before the later arguments (`[lines.eval-order]`).
- **[decide.map-default-lazy]** The `default:` of a map place or read is lazy: it is evaluated only when the key is missing, so a default that traps, fails or costs steps does none of that when the key exists. When it is evaluated it runs where `[decide.assign-order]` puts the place's key expression, before the value assigned. See `[map.default]`.
- **[decide.none-compare]** `<x> == none` and `<x> != none` on a type that is not optional (including a bare `<T>`) are refused, with a tip.
- **[decide.defaults]** A default for a parameter or a record field follows `[lines.constants]`'s rule (no `var`, no failing call) and runs at each call or construction. It may not name another parameter or field.
- **[decide.function-type-unit]** A function type that returns nothing is written `(<T>) -> ()`. `()` is not a value or a type of anything else. (The `-> <R>` omission is for `fn` declarations; in a type it would read as a tuple.)
- **[decide.discard]** A call whose value is not used may stand as a statement, unless it fails (then `try` or `match`, `[fail.must-mark]`).
- **[decide.inout-places]** A place passed `inout` is a name, a field path, an element `<xs>[<i>]`, or a map entry with a default, `<m>[<k>, default: <v>]`. `&<m>[<k>]` is refused. Two element places of one list overlap, constant indexes included (`[inout.one-place]`).
- **[decide.match-arms]** A duplicate arm, and an arm after `_`, are refused.
- **[decide.for-sources]** `for` over a `Set` or a `String` is refused, with the tip to write `.items` or `.chars`.
- **[decide.shadowing]** A local cannot be declared twice in one scope; an inner block may shadow an outer local.
- **[decide.file-imports]** A file in `use` is found relative to the importing file's folder. Files that import each other in a cycle are refused.
- **[decide.entry-points]** How a host calls a function is the interpreter's API, not the language's.

The built-in `host` package (a person's file as a `Blob`, `WallTime`, `persist` and `keep` fields, requests and their outcomes) is specified in [HOST.md](HOST.md); `Bytes` and `i64` stay here.

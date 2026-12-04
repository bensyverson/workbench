# Bench: a small language

Bench is a language for computation that must give the same answer in a browser, in C, in wasm and on a GPU. It is a small language of its own, and its few rules are meant to be learned in one sitting.

**The guarantee:** if the checker accepts a program, it runs. A function may fail on purpose, as a value its caller handles (Failure, below). The only stops at run time are named traps: an index out of range (which includes taking an item from an empty list), an integer result that does not fit its type, an integer division by zero, a conversion of a value that does not fit (`int(<x>)` of a non-whole or too-large float), and the host's budget for steps and call depth. There are no exceptions.

Syntax shown as `<name>` is a placeholder. Where a placeholder touches an operator or a bracket, this page puts a space between them (`0 ..< <n>`, `Set< <T> >`); the spaces are optional in code (`0..<n`, `Set<String>`). Files end in `.bench`.

## Lines and files

- **The first line of every file is `bench 1`**, the edition the file is written in.
- **No semicolons.** A newline ends a statement. A statement continues onto the next line only when its line ends with an operator, a comma or an open bracket, or when the next line starts with `.` or `?.` (a chain).
- Trailing commas are allowed in lists, maps, calls, records, enums and unions.
- Comments: `//`. A doc comment is `///` on the line before a declaration.
- **Imports.** `use "<file>.bench" { <name>, <name> }` after the edition line, or `use "<package>" { … }` for a package. Nothing enters scope bare that the braces don't name. `<name> as <other>` renames one on the way in, a type as well as a function. `use "<package>"` with no braces brings no bare names: every export is reached as `<package>.<name>`. `<package>.<name>` also reaches a name the braces imported.
- **The core is a prelude.** Its names (`min`, `max`, `abs`, `sqrt`, `pi`, …) are in scope in every file, but your own declarations and the names you import take their place: a file that imports a `min` and calls `min(…)` gets the imported one. `core.<name>` always reaches the core's, so write `core.min(<a>, <b>)` where you have shadowed `min`.
- **A clash between two of your own sources is refused.** When two `use`d packages, or a `use`d package and your own declaration, give one name, a use of the name is refused until it says which: `<package>.<name>` (or `<file>.<name>`), or rename one with `as`. This holds for types, functions, constants and name kinds alike.
- Declarations are private to their file unless marked `pub`, which goes first: `pub fn …`, `pub record …`, `pub let …`.
- **Top-level constants:** `let <NAME>: <T> = <value>`. The value may be any expression that uses no `var` (calls included: `Set([<a>, <b>])`, `<f>(<CONST>)`); it is computed once, before the program runs, and never changes. A constant may not fail. There are no top-level `var`s.
- **Type aliases:** `type <Name> = <T>`.
- Keywords may be field names: `<r>.type` is fine.
- Expressions are evaluated left to right, arguments included.
- Top-level declarations may come in any order, and functions may call each other in a cycle.

## Types at a glance

| Type | Values |
|---|---|
| `int` | a 32-bit signed integer, the default |
| `u8`, `u16`, `i16`, `u32` | sized integers, for bytes, hashes and small targets |
| `f64`, `f32` | 64- and 32-bit floats |
| `bool` | `true`, `false` |
| `String` | text |
| `Char` | one code point, literal `'<c>'` |
| `[<T>]` | a list |
| `[<K>: <V>]` | a map |
| `Set< <T> >` | a set (the outer `<` `>` are literal: `Set<String>`) |
| `Bytes` | a list of `u8`, packed |
| `(<T>, <U>)` | a tuple |
| `vec2`, `vec3`, `vec4` | small vectors of `f64` |
| `<T>?` | a `<T>` or `none` |
| `(<T>, <U>) -> <R>` | a function |
| `record`, `enum`, `union` | declared below |

## Values

**Every value is copied when it is assigned or passed.** `let <b> = <a>` and then changing `<b>` never changes `<a>`, for records, lists, maps, strings and everything else. A copy costs nothing until one of the two is changed. There are no references.

**To share something, store an id.** Keep the items in one list or map that the state owns, and keep the index or key wherever the item is needed: `<state>.<items>[<id>]`. A missing key gives `none`, never a crash.

**Types may contain themselves.** A record may hold a list, map or optional of its own type (a tree): `record <Node> { <kids>: [<Node>] }`. A union's case may hold its own union directly, or in a list, map or optional: `union <Expr> { <not>(<e>: <Expr>), <seq>(<items>: [<Expr>]), <lit>(<v>: int) }`. Two declarations may contain each other the same way.

## Numbers

- **A literal takes the type its place needs.** In `let <x>: f64 = 2`, the `2` is an `f64`. In `<f> * 2` with an `f64` `<f>`, so is the `2`. In `max(1, <f>)` with an `f64` `<f>`, so is the `1`. In `(<f> + 1) * 2` with an `f64` `<f>`, both literals are `f64`. **A place is anywhere the type is known:** an item of a list literal whose type is known, a `return`, an argument, a record's field, and each arm of an `if` or `match` whose type is declared (`let <x>: f64 = if <c> { 0 } else { 1 }`). With no context, `3` is an `int` and `3.0` is an `f64`. Exponents are written `1e-6`. Hexadecimal is `0x<digits>` (`0xd800`), an integer of whatever integer type its place needs.
- **Two types never mix.** `<int> + <f64>` is refused, and so is `<u8> + <int>`. Convert by naming the type: `f64(<n>)` is exact, and so is any conversion to an integer type that holds every value of the source (**widening**: `int(<u16>)`, `u32(<u8>)`). Every other conversion (`int(<x>)` of a float, `u8(<n>)` of an `int`) traps unless the value is whole and in range. Comparisons across types compare true values.
- Operators: `+ - * / % **`, unary `-`, comparisons `== != < <= > >=`, and compound assignment `+= -= *= /= %=`.
- `/` on integers truncates toward zero. `%` is the remainder with the dividend's sign, on integers and floats (`-7 % 12` is `-7`; `5.5 % 2.0` is `1.5`), as in JavaScript. `**` is a power (`2 ** 10`; on integers the exponent must be 0 or more).
- Wrapping on purpose: `+% -% *%`. Stopping at the type's limit: `+| -|`. Bit operations on integers: `& | ^ ~ << >>`.
- Floats follow IEEE 754, so `-0 == 0` is `true` (print shows `0` for both). `inf` and `nan` are `f64` constants. `<x>.isNan` and `<x>.isFinite` test a float.
- Math functions, on either float type: `abs`, `min`, `max`, `floor`, `ceil`, `trunc`, `sqrt`, `exp`, `log`, `sin`, `cos`, `tan`, `atan2`, `hypot` (two or three arguments, as `Math.hypot`), `sign` (-1 or 1, a zero keeping its sign, `nan` for `nan`, as `Math.sign`), `pow`, and the constant `pi`. **They give the same bits on every backend**, because Bench brings its own. `min` and `max` give `nan` if either side is `nan`, and order `-0` below `0`, as JavaScript's `Math.min` and `Math.max` do. `pow` gives the same results as JavaScript's `Math.pow` on the values both get right; Bench's own is used everywhere, so it never differs between backends. `abs`, `min` and `max` work on integers too.
- **Rounding names its rule**, because languages disagree about halves:
  - `roundHalfUp`: halves go toward +∞, so `-2.5` gives `-2.0`, as JavaScript's `Math.round`;
  - `roundHalfAway`: halves go away from zero, so `-2.5` gives `-3.0`, as Swift and C;
  - `roundHalfEven`: halves go to the even neighbor.

  There is no bare `round`.
- Parsing: `<s>.toF64()` returns `f64?` and `<s>.toInt()` returns `int?`, `none` unless the whole string is a number. `toF64` reads back everything a float prints as, including `inf`, `-inf` and `nan`. It does not trim: `" 1"` and `""` give `none` (JavaScript's `Number` gives 1 and 0, so a port of it marks DIFFERS).

## Calls on a value

**`<a>.<f>(<b>, <c>)` means `<f>(<a>, <b>, <c>)`.** It finds the functions named `<f>` in scope, by `use` or in this file, whose first parameter takes `<a>`'s type. So `sqrt(<x>)` and `<x>.sqrt()` are the same call. A function that returns a new value chains, and that is how Bench builds a value step by step:

```
fn <start>(<args>) -> <T> { … }
fn <step>(<v>: <T>, <args>) -> <T> { … }    // returns a new <T>
let <result> = <start>(…).<step>(…).<step>(…)
```

There are no methods, no classes and **no overloading**. One name means one function in a scope. When two functions named `<f>` come from two of your sources (two packages, or a package and your own file), a call is refused until it names which (Lines and files: `<package>.<f>(…)`, or `as`); one from the core is simply shadowed, and `core.<f>(…)` reaches it. A parameter or local may take a library function's or constant's name (`tan`, `count`, `inf`). Inside its scope the name means the local.

Arguments are passed by position. A parameter with a default may be left off the end. A top-level function can be passed by name as an argument: `<xs>.map(<fnName>)`.

## Changing a value in place: `inout`

A parameter marked `inout` may be changed, and the change is seen by the caller. It is marked at both ends:

```
fn <name>(<p>: inout <T>, <q>: <U>) -> <R> { <p>.<field> = … }
<name>(&<v>, <q>)          // <v> must be a var
```

- An `inout` parameter lasts only for the call. It cannot be stored, returned or assigned by a lambda.
- **One place, one name per call.** The checker refuses `<f>(&<a>, &<a>)`, `<f>(&<a>.<x>, <a>)` (a change and a read of overlapping places) and `<f>(&<xs>[<i>], &<xs>[<j>])`. Two different fields of one record are fine: `<f>(&<a>.<x>, &<a>.<y>)`. To swap two items, use `<xs>.swapAt(<i>, <j>)`.
- A call on a value cannot pass it `inout` to your own function: write `<f>(&<v>)`, not `<v>.<f>()`. The changing functions that lists, maps and sets bring (`push`, `removeFirst`, `truncate`, `insert`, `remove` …) are the exception: call them on the `var`, `<xs>.push(<x>)`.
- An `inout` parameter may be passed on: inside `<f>`, `<g>(&<p>)` hands the same place to `<g>`.
- A function type cannot carry `inout`. A lambda's parameters are plain.
- **A change through `inout` is made at once, in place.** If the callee fails after changing it (Failure, below), the changes it made stay: the caller's `var` holds them whether the call gave a value or a failure. So a failing walk still leaves its counts in `<st>`, and the caller can report them.
- **Pass what a call only reads as a plain value, and only what it changes as `inout`.** A copy costs nothing until it is changed, so a large read-only context passed by value is free:

  ```
  fn <walk>(<n>: <Node>, <ctx>: <Ctx>, <st>: inout <State>) -> <R> { … <walk>(<kid>, <ctx>, &<st>) … }
  ```

  `<ctx>` holds everything the walk only reads, passed by value; `<st>` is one record holding everything it changes (counters, limits used, output so far), passed `inout`. Two parameters, however much state there is.

## Strings

- `"<text>{<expr>}<text>"`: braces put the value of any expression in the string.
  - `{<x>:.<n>}` prints a float with `<n>` decimal places, as JavaScript's `toFixed(<n>)`: it rounds the float's exact value, so `1.005` (stored just below) prints `1.00`, an exact tie goes away from zero, and a negative that rounds to zero keeps its sign (`-0.00`).
  - A plain `{<x>}` prints the shortest decimal that reads back as the same number: `0.1`, `12`, `-3.5`, `1e+21`. Exponent form is used at 1e21 and above and below 1e-6, as JavaScript's `String(<x>)`. `-0` prints `0`, and a whole float prints without `.0`. `inf`, `-inf` and `nan` print as those words.
  - Any expression may go in the braces, string literals included: `"{<xs>.join(", ")}"`.
  - `{<n>:,}` prints a number with a comma every three digits (`3,000,000`); with decimals, `{<x>:,.<n>}`.
  - Escapes: `\{`, `\}`, `\"`, `\\`, `\n`, `\r`, `\t`. A `Char` literal takes the same escapes, and `\'`: `'\n'`, `'\''`.
- Strings are compared with `==` and joined with `+` (and `+=`).
- **`<`, `<=`, `>`, `>=` order strings by code point**, and `Char`s by their code. So `<xs>.sorted((<a>, <b>) => <a> < <b>)` sorts strings by code point. (JavaScript's default sort compares UTF-16 units instead; the two orders differ only between a character past U+FFFF and one from U+E000 to U+FFFF. A port that keeps JavaScript's order compares `<s>.units`.)
- `<c>.code` is a `Char`'s `int`, and `Char(<n>)` makes one. `<c>.isSpace` and `<c>.isDigit` test a `Char`.
- `<s>.chars` is the string's code points, a list of `Char`. `<s>.units` is its UTF-16 code units, a list of `u16`. `<s>.utf8` is its UTF-8 `Bytes`, and `String(utf8: <b>)` returns `String?`. `String(units: <us>)` makes a string from UTF-16 code units (`String?`: `none` for a lone surrogate), so `String(units: <s>.units.slice(<a>, <b>))` slices in UTF-16 units. `<s>.length` is refused: say which unit you mean, `<s>.chars.count` or `<s>.units.count`.
- No regular expressions, case conversion or locale comparison.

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
| `String(<chars>: [Char])` | a string from code points |

## Absence

- `<T>?` holds a `<T>` or `none`. Any type may be optional, and a record field may have an optional type. A `<T>` is accepted where a `<T>?` is expected. An optional compares with `==` to a plain value (`<int?> == 3`).
- `<a>?.<field>` is `none` when `<a>` is. `<a> ?? <fallback>` gives the fallback when `<a>` is `none`. Mixing `??` with arithmetic needs parentheses.
- **An optional is opened by testing it.** After a test that rules `none` out, the name is a plain `<T>` for as long as the test holds:
  - `if <x> != none { … }`: inside, `<x>` is a `<T>`;
  - `if <x> == none { return <y> }` (or `break`, `continue`): after it, `<x>` is a `<T>`;
  - the `else` of `if <x> == none { … } else { … }` sees a `<T>`;
  - `<x> != none && <x>.<field> > 0`: the right side sees a `<T>`.

  A block counts as returning when every path through it ends in `return`, `break`, `continue`, `fail(…)` or a call that never returns.

  This works on local names, parameters, field paths (`<r>.<field>`) and **map reads `<m>[<k>]`** whose map and key are such names, paths or constants (`if <r>[<k>] != none { … <r>[<k>] … }`), since nothing else can change them. It stops at the next assignment to that name or path. To test what a call returns, put it in a `let` first.
- **`unwrap` opens optionals inside an expression**, such as a lambda's body: `unwrap(<a>, <b>, (<x>, <y>) => <expr>)` gives `<expr>` with each argument opened, or `none` when any is `none`. It takes one to three optionals. `unwrap(<a>, (<x>) => <expr>, else: <v>)` gives `<v>` instead of `none`, so its result is plain. (It is an ordinary generic function: `fn unwrap<A, R>(<a>: A?, <f>: (A) -> R) -> R?`.)
- There is no `if let` or `guard let`. The checker refuses them, and its fix shows the test above.
- Conditions take `bool` only.

## Failure

A function that can fail says so after its return type, and its caller decides what to do:

```
fn <name>(<args>) -> <T> fails            // the failure is a String message
fn <name>(<args>) -> <T> fails <E>        // the failure is an <E>: an enum, union or record you declare
```

- `fail(<e>)` returns the failure to the caller: a `String` for plain `fails`, an `<E>` for `fails <E>`. **`fail(…)` is also an expression that never gives a value**, so it fits wherever a value of any type is expected: `let <k> = <x> ?? fail("<message>")`, or one arm of an `if` or `match` expression. A block or arm that ends in `fail(…)` needs no `return` after it.
- **`try <call>` gives the call's value, or passes its failure up.** It works only inside a function that fails with the same type, and it may mark a call anywhere an expression goes: `let <v> = try <call>`, `return try <call>`, `<f>(try <g>(<x>), try <h>(<y>))`, `<acc> += try <call>`, `-try <call>`, and a lambda body passed where the parameter's function type fails, `<xs>.map((<x>) => try <f>(<x>))`. Calls run left to right, and the first failure stops the rest.
- **A failure that carries data.** With `fails <E>`, `<E>` may be a record or a union whose cases carry what the caller needs, such as the output made before the failure:

  ```
  record <Stopped> { message: String, <partial>: [<T>] }
  fn <run>(<args>) -> <R> fails <Stopped> { … fail(<Stopped>(message: "<text>", <partial>: <so far>)) … }
  ```
- **Anywhere else, handle it with `match`.** Every case of `<E>` must be covered:

  ```
  match <call> {
    .ok(<v>) => …
    .failed(<e>) => …                      // for fails <E>: match <e> { … } to branch on its cases
  }
  ```
- **A failure undoes nothing.** Changes made through an `inout` parameter before the failure stay made (`inout`, above), so a caller that matches `.failed` still sees them.
- A failure of another type is not passed up by itself. `match` it and `fail` with your own type.
- A call to a failing function must be marked `try` or taken apart with `match`. Using its value plainly is refused.
- There is no `throw`, no `catch` and no `do`. `throw` is refused, and its fix is `fail(…)`. A trap is not a failure: nothing can catch it.
- A function type may fail too: `(<T>) -> <R> fails` or `(<T>) -> <R> fails <E>`. A lambda passed for it may use `fail` and `try`. Calling a function value that fails is like any failing call: `try <f>(<x>)`, or `match <f>(<x>) { .ok(<v>) => … .failed(<e>) => … }`.
- When the reason does not matter, an optional (`<T>?`) is simpler than failing.

## Records, enums and unions

- `record <Name> { <field>: <T>, <field>: <T> = <default> }`. Make one with `<Name>(<field>: <v>, …)`. Fields with a default, and optional fields (which default to `none`), may be left out. Where the type is expected, `.(<field>: <v>, …)` works too.
- A record in a `var` can change: `<r>.<field> = <v>`, `<r>.<field> += <v>`, also through a list: `<xs>[<i>].<field> = <v>`, and into a map in a field: `<r>.<m>[<k>] = <v>` (on a `var` or an `inout` parameter). `<r>.with(<field>: <v>, <field>: <v>)` returns a copy with those fields changed.
- `==` and `!=` compare contents, for records, lists and every other type. Records, lists and tuples may be map keys and set members.
- `enum <Name> { <a>, <b>, <c> }`. A member is `<Name>.<a>`, or `.<a>` where the type is expected.
- `union <Name> { <a>(<field>: <T>), <b> }`, made with `.<a>(<field>: <v>)` and taken apart with `match`:

  ```
  match <u> {
    .<a>(<field>) => <expr or block>
    .<b> => <expr or block>
  }
  ```

  A pattern binds a case's fields **by name**, in any order, and may leave some out: `.<c>(<field2>, <field1>)`. `.<c>(<field>: <local>)` binds a field under another name.

  A `match` must cover every case, and `_` matches the rest. One arm may take several patterns: `.<a>, .<b> => …` or `"<x>", "<y>" => …`.
- **`match` is also an expression:** `let <x> = match <v> { … }`, `return match <v> { … }`. There, each arm is an expression. In a statement `match`, an arm may be a block, and a `return` in it returns from the function.
- A `match` whose every arm returns ends the function: no `return` is needed after it. `match` also works on enums, ints, `Char`s and strings. `<u> is .<a>` tests the case alone.
- Tuples: `(<T>, <T>)`, made with `(<a>, <b>)`, read with `let (<a>, <b>) = <t>` (or `let (<a>, _) = <t>` to skip one) or `<t>.0`, `<t>.1`.

## Lists, maps and sets

- `[<T>]`. Literal `[<a>, <b>]`; `[<T>]()` is an empty list, and so is `[]` wherever the type is known (an empty map too, where a map's type is known) (`var <xs>: [<T>] = []`, an argument, a field); `<xs> + <ys>` joins two lists. `[<T> max <n>]` is a list that never holds more than `<n>` items, which some targets (a GPU, a small machine) require.
- A list in a `var` can change, and so can one at any place you could assign (`<r>.<xs>.push(<x>)`, `<m>[<k>, default: []].push(<x>)`): `push(<x>, …)`, `<xs>[<i>] = <v>`, `swapAt(<i>, <j>)`, `truncate(<n>)` (keep the first `<n>` items; nothing happens when there are fewer), and `removeFirst()` and `removeLast()`, which return the item and **trap on an empty list**, as `<xs>[0]` does. Test `count` or `first` first. Draining a queue:

  ```
  while <q>.count > 0 {
    let <x> = <q>.removeFirst()
    …                                  // may push more onto <q>
  }
  ```
- `<xs>[<i>]` traps when `<i>` is out of range; `<xs>.get(<i>)` returns `<T>?`. `first` and `last` are `<T>?`.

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

- A map: `[<K>: <V>]`, literal `[<k>: <v>, …]`, empty `[<K>: <V>]()`.
  - `<m>[<k>]` returns `<V>?`, and `<m>[<k>] = <v>` sets it on a `var`.
  - `remove(<k>)`, `keys` (in insertion order), `values`, `count`, `contains(<k>)`.
  - Every read is optional. **To change an entry in place, name its default:** `<m>[<k>, default: <v>]` is a place that holds the entry, set to `<v>` first if the key is missing, so `<m>[<k>, default: 0] += 1` counts and `<m>[<k>, default: <Rec>()].<field> += 1` changes one field of an entry. As a read, `<m>[<k>, default: <v>]` gives a plain `<V>`. `<m>[<k>] += <v>` is refused, with the `default:` form as the fix.
- A set: `Set< <T> >`, made from any list, `Set(<xs>)`, empty `Set< <T> >()`. It has `insert(<x>)` and `remove(<x>)` on a `var`, and `contains`, `count` and `items` (in insertion order).

## Vectors

`vec2(<x>, <y>)`, `vec3(<x>, <y>, <z>)` and `vec4(…)`. Each has the fields `.x .y .z .w`, which `<v>[<i>]` also reads by an `int` index (trapping out of range), and `<v>.with(<field>: <f>)` as a record has and the operators `+ -` between two of the same size, `*` and `/` by an `f64`. The functions are `dot`, `length`, `normalize`, `mix(<a>, <b>, <t>)`, and `cross` on `vec3`.

**Their order of operations is fixed**, so a vector expression gives the same bits as the same arithmetic written on its parts: `+ - * /` go component by component; `dot(<a>, <b>)` is `<a>.x * <b>.x + <a>.y * <b>.y + <a>.z * <b>.z`, added left to right; `length(<v>)` is `sqrt(dot(<v>, <v>))`; `normalize(<v>)` is `<v> / length(<v>)`; `mix(<a>, <b>, <t>)` is `<a> + (<b> - <a>) * <t>`.

## Variables and functions

- `let` cannot be assigned again; `var` can. Locals take their type from their value. Write one when the value doesn't say: `var <xs>: [<T>] = []`. A `let` or `var` with no value is fine if every path assigns it before it is read, through every branch of an `if` or every arm of a `match`: `let <x>: <T>`.
- **A function declares every parameter type and its return type:** `fn <name>(<a>: <T>, <b>: <T> = <default>) -> <R> { … }`. A function that returns nothing omits `-> <R>`. `return` is required. Parameters are like `let`: copy one into a `var` to change it locally, or mark it `inout`.
- A parameter that takes a function is typed `(<T>, <U>) -> <R>`.
- A lambda is `(<a>, <b>) => <expr>` or `(<a>) => { … return <v> }`, and `() => <expr>` takes no parameters. A block lambda needs `return` when it gives a value. Passed as an argument, a lambda takes its types from the parameter. In a local `let`, write its types: `let <f> = (<a>: <T>) -> <R> => <expr>`. A lambda may read the variables around it but never assign them: return a new value instead, or pass an `inout` parameter to a named function. A function can be passed and kept in a local `let`, but not stored in a record or list, or returned.
- Recursion is allowed.
- `if <c> { … } else if <c> { … } else { … }` (no parentheses needed) also works as an expression: `let <x> = if <c> { <a> } else { <b> }`.
- Loops:
  - `for <x> in <xs>`;
  - `for _ in 0 ..< <n>` when the index is not used (an unused loop name is not an error either);
  - `for <i> in 0 ..< <n>`, a range where `..<` leaves the end out (it binds looser than arithmetic: `0 ..< <n> + 1` runs to `<n>`), so `<i>` runs from 0 to `<n>` - 1, and either bound may be any `int` expression;
  - `for (<i>, <x>) in <xs>.indexed()`, `for (<k>, <v>) in <m>`, and `for (<a>, <b>) in <a list of tuples>`;
  - `while <c>`, `break`, `continue`.

  There is no `..` without `<`.
- `&&`, `||` and `!` take `bool`.

## Generic functions

A function may take **type parameters**, written after its name, for a function that works the same on any type:

```
fn <name><T>(<xs>: [<T>], <test>: (<T>) -> bool) -> <T>? { … }
fn <name><K, V>(<m>: [<K>: <V>], <f>: (<V>) -> <V>) -> [<K>: <V>] { … }
```

- **A call never names the types:** they come from the arguments, and from the place for an argument such as `[]` or `none`. A call whose types its arguments don't settle is refused.
- **Inside, a `<T>` can only be moved and compared for equality:** copied, passed, returned, stored in a list, map, set, optional, tuple or record field of type `<T>`, and compared with `==` and `!=`. Nothing else: no arithmetic, no `<`, no fields. For more, take a function as a parameter, as `sorted` takes `<less>`: `fn <least><T>(<xs>: [<T>], <less>: (<T>, <T>) -> bool) -> <T>?`.
- Only functions are generic: records, unions and aliases are not. (One exception, in defining a language: a union used as a builder's field may have a case that uses a `<T>` its own fields fix together; `modules.md` says how.)
- Each type a function is called with gets its own copy, so a generic function costs nothing at run time.

## Coming from JavaScript

| JavaScript | Bench |
|---|---|
| `const x = …` | `let <x> = …` |
| `x ? a : b` | `if <x> { <a> } else { <b> }` |
| `Math.max(a, b)`, `Math.sqrt(x)` | `max(<a>, <b>)`, `sqrt(<x>)` (no `Math.`) |
| `Math.round(x)` | `roundHalfUp(<x>)` |
| `Math.pow(a, b)`, `a ** b` | `pow(<a>, <b>)` or `<a> ** <b>` |
| `Infinity`, `NaN`, `Number.isFinite(x)` | `inf`, `nan`, `<x>.isFinite` |
| `Number(s)`, `parseFloat(s)` | `<s>.trim().toF64()`, an optional (`toF64` doesn't trim; `""` is `none` where `Number` gives 0) |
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
| regular expressions | string functions, or a loop over `<s>.chars` |

## Not in the language

Classes, methods, `this`, references, `null`, `undefined`, exceptions (`throw`, `catch`), inheritance, overloading, implicit conversions, truthiness, regular expressions, mutable globals, `async`, threads, the clock and random numbers (both are passed in), generic records and unions, and constraints on a type parameter (traits, interfaces, protocols).

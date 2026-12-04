# Bench (draft C): a small language

Bench is a language for computation that must run the same in a browser, in C, in wasm and on a GPU. In this draft Bench is a small language of its own. Its few rules are meant to be learned in one sitting.

**The guarantee:** if the checker accepts a program, it runs. The only stops at run time are these traps: an index out of range, an `int` result that does not fit, an integer division by zero, and `int(<x>)` of a value that is not a whole number in range. There are no exceptions.

Syntax shown as `<name>` is a placeholder. Files end in `.bench`.

## Lines and files

- **No semicolons.** A newline ends a statement. A statement continues onto the next line only when its line ends with an operator, a comma or an open bracket, or when the next line starts with `.` or `?.` (a chain).
- Comments: `//`. A doc comment is `///` on the line before a declaration.
- `use "<file>.bench" { <name>, <name> }` at the top of a file. Declarations are private to their file unless marked `pub`.

## Numbers

| Type | What it is |
|---|---|
| `int` | a 32-bit signed integer; a result that does not fit traps |
| `f64` | a 64-bit float |
| `f32` | a 32-bit float |

- A literal takes the type its place needs. With no context, `3` is an `int` and `3.0` is an `f64`.
- **Two types never mix**: `<int> + <f64>` is refused. Convert with `f64(<n>)` (exact) or `int(<x>)` (traps unless whole and in range). Comparisons across types compare true values.
- `/` on `int` truncates toward zero; `%` is the remainder, with the dividend's sign.
- Wrapping on purpose: `+% -% *%`. Stopping at the type's limit: `+| -|`.
- Floats follow IEEE 754; `inf` and `nan` exist, and `<x>.isNan` tests for NaN.
- Math functions: `abs`, `min`, `max`, `floor`, `ceil`, `trunc`, `round` (halves go away from zero: `round(-2.5)` is `-3.0`), `sqrt`, `sin`, `cos`, `tan`, `atan2`, `hypot`, `sign`, `pow`, and the constant `pi`. `floor` and the others return the float type they were given.
- Parsing: `<s>.toF64()` returns `f64?` and `<s>.toInt()` returns `int?`, `none` unless the whole string is a number.

## Calls on a value

**`<a>.<f>(<b>, <c>)` means `<f>(<a>, <b>, <c>)`** for any function `<f>` whose first parameter takes `<a>`'s type. So `sqrt(<x>)` and `<x>.sqrt()` are the same call, and a function that takes a value and returns a new one chains: `<v>.<f>(…).<g>(…)`. There are no methods and no classes; this is the only kind of call on a value.

## Strings

- `"<text>{<expr>}<text>"`: braces put a value in the string. `{<x>:.<n>}` prints a float with `<n>` decimal places, rounding halves away from zero; a plain `{<x>}` prints the shortest decimal that reads back as the same number (`0.1`, `12`, `-3.5`; `-0` prints `0`; a whole float prints without `.0`). `\{` is a literal brace.
- Strings are compared with `==` and joined with `+`.
- A `Char` is one code point. Its literal is `'<c>'`; `<c>.code` is its `int`; `Char(<n>)` makes one.
- `<s>.chars` is the string's code points, a list of `Char`. `<s>.units` is its UTF-16 code units, a list of `int`. `<s>.length` is refused; say which unit you mean: `<s>.chars.count` or `<s>.units.count`.
- `trim`, `split(<sep>)`, `startsWith`, `endsWith`, `contains`, `replace(<old>, <new>)`, `slice(<a>, <b>)` (in code points), `indexOf(<sub>)` (returns `int?`, in code points), `repeat(<n>)`, `String(<chars>)` (a string from a list of `Char`). `<c>.isSpace` and `<c>.isDigit` test a `Char`.
- No regular expressions, case conversion or locale comparison.

## Absence

- `<T>?` holds a `<T>` or `none`. Any type may be optional, and a record field may have an optional type.
- `<a>?.<field>` is `none` when `<a>` is. `<a> ?? <fallback>` gives the fallback when `<a>` is `none`. Mixing `??` with arithmetic needs parentheses.
- **An optional is opened only by binding it to a new name:**
  - `if let <x> = <expr> { … } else { … }`
  - `guard let <x> = <expr> else { return <y> }`, after which `<x>` is in scope
  - `if let <x> = <expr>, <condition> { … }` chains like `&&`
- `<a> == none` tests and opens nothing.
- Conditions take booleans only.

## Records, enums and unions

- `record <Name> { <field>: <T>, <field>: <T> = <default> }`. Make one with `<Name>(<field>: <v>, …)`; fields with a default may be left out. Where the type is expected, `.(<field>: <v>, …)` works too.
- Records are values: assigning or passing one copies it. A record in a `var` can change: `<r>.<field> = <v>`. `<r>.with(<field>: <v>)` returns a copy with one field changed.
- `==` compares contents, for records, lists and every other type.
- `enum <Name> { <a>, <b>, <c> }`. A member is `<Name>.<a>`, or `.<a>` where the type is expected.
- `union <Name> { <a>(<field>: <T>), <b> }`, made with `.<a>(<field>: <v>)` and taken apart with `match`:

  ```
  match <u> {
    .<a>(<field>) => <expr or block>
    .<b> => <expr or block>
  }
  ```

  A `match` must cover every case; `_` matches the rest. `match` also works on enums, ints and strings. `<u> is .<a>` tests the case alone.
- Tuples: `(<T>, <T>)`, made with `(<a>, <b>)`, read with `let (<a>, <b>) = <t>` or `<t>.0`.

## Lists and maps

- `[<T>]`. Literal `[<a>, <b>]`; `[<T>]()` is an empty list; `<xs> + <ys>` joins two lists.
- Lists are values. A list in a `var` can change: `push(<x>)`, `pop()` (returns `<T>?`), `<xs>[<i>] = <v>`.
- `<xs>[<i>]` traps when `<i>` is out of range; `<xs>.get(<i>)` returns `<T>?`. `first` and `last` are `<T>?`.
- `count`, `map`, `filter`, `reduce(<initial>, <f>)`, `any`, `all`, `find` (`<T>?`), `indexOf(<x>)` (`int?`), `contains`, `slice(<a>, <b>)`, `reversed()`, `sorted(<less>)` (stable), `join(<sep>)` (on a list of strings), `flatMap`, `indexed()` (a list of `(int, <T>)`), `List(<n>, <f>)` (a list of `<n>` items, `<f>` given each index).
- A map: `[<K>: <V>]`, literal `[<k>: <v>, …]`, empty `[<K>: <V>]()`. `<m>[<k>]` returns `<V>?`; `<m>[<k>] = <v>` on a `var`; `keys` in insertion order.

## Variables and functions

- `let` cannot be assigned again; `var` can. Locals take their type from their value; write one when it does not say (`var <xs>: [<T>] = []`).
- **A function declares every parameter type and its return type:** `fn <name>(<a>: <T>, <b>: <T> = <default>) -> <R> { … }`. A function that returns nothing omits `-> <R>`. `return` is required.
- A lambda is `(<a>, <b>) => <expr>` or `(<a>) => { … }`, typed by where it is passed. A lambda may read the variables around it but never assign them. A function can be passed as an argument and kept in a local `let`, but not stored in a record or list, or returned.
- Recursion is allowed.
- `if <c> { … } else { … }` (no parentheses needed) works as an expression: `let <x> = if <c> { <a> } else { <b> }`.
- Loops: `for <x> in <xs>`, `for <i> in <a>..<b>` (`<b>` excluded), `for (<i>, <x>) in <xs>.indexed()`, `while <c>`, `break`, `continue`.
- `&&`, `||` and `!` take booleans.

## Not in the language

Classes, methods, `this`, `null`, `undefined`, exceptions, inheritance, `var` hoisting, implicit conversions, truthiness, globals, the clock and random numbers (both are passed in).

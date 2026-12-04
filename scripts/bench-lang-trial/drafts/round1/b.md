# Bench (draft B): JavaScript with a few tweaks

Bench is a language for computation that must run the same in a browser, in C, in wasm and on a GPU. In this draft **Bench looks like JavaScript with TypeScript's type annotations, plus seven tweaks.** Everything else means what it means in JavaScript, or it is refused.

**The guarantee:** if the checker accepts a program, it runs. The only stops at run time are these traps: an index out of range, an `int` result that does not fit, an integer division by zero, and `int(<x>)` of a value that is not a whole number in range. There are no exceptions.

Syntax shown as `<name>` is a placeholder. Files end in `.bench`.

## The seven tweaks

1. **Values are copied.** Assigning or passing a record or list copies it, so changing one copy never changes another.
2. **One absence, `none`.** An optional type is written `<T>?`. There is no `null` or `undefined`. A function that gives JavaScript's `-1`, `NaN` or `undefined` for "not found" or "not a number" gives `none` instead.
3. **`==` compares contents** for every type, records and lists included. `===` is refused.
4. **`int` is its own type**, a 32-bit integer that traps on overflow, beside `float`.
5. **Strings name their unit**: `<s>.length` is refused; say whether you mean code units or code points.
6. **No semicolons.** A newline ends a statement.
7. **Lambdas cannot assign** the variables around them.

## Lines and files

- A statement continues onto the next line only when its line ends with an operator, a comma or an open bracket, or when the next line starts with `.` or `?.` (a chain).
- Comments: `//` and `/** … */`.
- `import { <name> } from "./<file>.bench"`; `export` before a declaration.

## Numbers

| Type | What it is |
|---|---|
| `int` | a 32-bit signed integer; a result that does not fit traps |
| `float` | a 64-bit float (JavaScript's number) |
| `f32` | a 32-bit float; every operation on it rounds to 32 bits |

- A literal takes the type its place needs. With no context, `3` is an `int` and `3.0` is a `float`.
- **Two types never mix**: `<int> + <float>` is refused. Convert with `float(<n>)` (exact) or `int(<x>)` (traps unless whole and in range). Comparisons across types compare true values.
- `/` on two `int` is refused (JavaScript would give a fraction). Write `div(<a>, <b>)` (truncates toward zero) or convert to `float`. `%` is the remainder, with the dividend's sign.
- Wrapping on purpose: `+% -% *%`. Stopping at the type's limit: `+| -|`.
- `float` follows IEEE 754; `Infinity` and `NaN` exist, and `isNaN(<x>)` tests for NaN.
- `Math`: `abs`, `min`, `max`, `floor`, `ceil`, `trunc`, `round` (JavaScript's: halves go up), `sqrt`, `sin`, `cos`, `tan`, `atan2`, `hypot`, `sign`, `PI`, and `**`. They take and return `float`, except `abs`, `min` and `max`, which keep their arguments' type. `Math.random` is refused.
- Parsing: `parseFloat(<s>): float?` and `parseInt(<s>): int?` return `none` unless the whole string is a number (no surrounding spaces).

## Strings

- Compared with `==`. Template literals: `` `<text>${<expr>}<text>` ``. A `float` in a template prints as JavaScript prints it: the shortest decimal that reads back as the same number (`0.1`, `12`, `-3.5`; `-0` prints `0`). `<x>.toFixed(<digits>)` rounds to that many places.
- `<s>.codeUnits` is the string's UTF-16 code units, a list of `int`. `<s>.chars` is its code points, a list of one-character strings. Both have `length` and indexing. `for (const <ch> of <s>.chars)` walks the characters. `for…of` on a string itself is refused.
- Allowed: `slice` and `indexOf` (in code units), `includes`, `startsWith`, `endsWith`, `trim`, `split(<string>)`, `padStart`, `padEnd`, `repeat`, `String.fromCodePoint(<n>)`, `<ch>.codePoint` (the `int` of a one-character string), `+` between two strings.
- Refused: `<s>[<i>]`, `charCodeAt`, regular expressions, case conversion, `localeCompare`, `<string> + <number>`.

## Absence

- `<T>?` holds a `<T>` or `none`. An optional parameter is `<name>: <T>?` or has a default: `<name>: <T> = <value>`.
- A record field is always present; its type may be optional.
- `<a>?.<field>`, `<a> ?? <fallback>`. Mixing `??` with arithmetic needs parentheses.
- Use an optional only after narrowing: `if (<x> == none) { return <y> }`, and after that `<x>` is a `<T>`. Narrowing works on fields and on `let` variables until they are assigned again.
- Conditions take booleans only: `if (<x>)` with a non-boolean `<x>` is refused.

## Records, tags and unions

- `type <Name> = { <field>: <T>, <field>: <T> }`. A literal `{ <field>: <value>, … }` takes its type from where it goes; shorthand `{ <field> }` works; spread `{ ...<r>, <field>: <v> }`.
- A record in a `let` can change: `<r>.<field> = <v>`. In a `const` it cannot. Because values are copied, a change never reaches another variable.
- Tags are string literal unions: `type <Tag> = "<a>" | "<b>"`.
- A tagged union: `type <U> = { kind: "<a>", <field>: <T> } | { kind: "<b>", <field>: <T> }`, narrowed by `switch (<u>.kind)` or `if`. A `switch` on a union must cover every case, and every `case` must end in `return`, `break` or `continue`.
- Tuples: `[<T>, <T>]`, destructured with `const [<a>, <b>] = <t>`.

## Lists and maps

- `<T>[]`. Literal `[<a>, <b>]`; spread `[...<xs>, <x>]`.
- A list in a `let` can change: `push`, `pop` (returns `<T>?`), `<xs>[<i>] = <v>`, `reverse()`, `sort(<compare>)` (stable; the compare function is required). These change that variable's own copy only.
- `<xs>[<i>]` traps when `<i>` is out of range; `<xs>.at(<i>)` returns `<T>?` (negative counts from the end).
- Allowed: `length`, `map`, `filter`, `reduce(<f>, <initial>)`, `some`, `every`, `find` (`<T>?`), `findIndex` and `indexOf` (`int?`, `none` when absent), `includes`, `slice`, `concat`, `flatMap`, `join`, `toReversed`, `toSorted(<compare>)`, `entries()`, `range(<n>)` and `range(<a>, <b>)` (lists of `int`), `Array.from({ length: <n> }, (<_>, <i>) => <value>)`.
- Refused: `forEach` (use `for…of`), `splice`, holes, `for…in`.
- A map: `Map<<K>, <V>>`, with the literal `new Map([[<k>, <v>], …])`. `<m>.get(<k>)` returns `<V>?`; `has`; `set` on a `let`. It iterates in insertion order.

## Variables and functions

- `const` and `let`; `var` is refused. Locals take their type from their value; write one when the value does not say (`let <xs>: <T>[] = []`).
- **A top-level function declares every parameter type and its return type:** `function <name>(<a>: <T>, <b>: <T> = <default>): <R> { … }`. A function that returns nothing omits `: <R>`.
- Arrow functions `(<a>) => <expr>` or `(<a>) => { … }` take their types from where they are passed. A lambda may read the variables around it but never assign them. A function can be passed as an argument and kept in a local `const`, but not stored in a record or list, or returned.
- Recursion is allowed.
- Control flow: `if`/`else`, `switch`, `for (const <x> of <xs>)`, `for (let <i> = <a>; <i> < <b>; <i>++)` (the counting form only), `while`, `break`, `continue`, `return`, and the ternary `<c> ? <a> : <b>`.

## Also refused

`class`, `this`, `new` (except `new Map`), prototypes, `throw` and `try`, `delete`, `in`, `typeof`, `instanceof`, `any`, `as` casts, getters and setters, generators, `async`, labels, `Date`, `JSON`, `console`, and every global not listed here.

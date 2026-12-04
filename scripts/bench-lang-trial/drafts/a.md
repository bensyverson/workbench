# Bench (draft A): strict TypeScript

Bench is a language for computation that must run the same in a browser, in C, in wasm and on a GPU. In this draft **every Bench program is valid TypeScript, and it means exactly what it means when run as JavaScript.** Bench is a subset: it refuses the parts of TypeScript that are unsafe, ambiguous or host-dependent, and it never gives a familiar line a new meaning.

**The guarantee:** if the checker accepts a program, it runs. The only stops at run time are these traps: an index out of range (or not a whole number), an `i32` result that does not fit, an integer division by zero, and `toI32` of a value that is not a whole number in range. There are no exceptions.

Syntax shown as `<name>` is a placeholder.

## Lines and files

- **No semicolons.** A newline ends a statement. A statement continues onto the next line only when its line ends with an operator, a comma or an open bracket, or when the next line starts with `.` or `?.` (a chain).
- Comments: `//` and `/** … */`.
- A file is a module: `import { <name>, <name> } from "./<file>.ts"` and `export` before a declaration. The prelude types `i32` and `f32` need no import.

## Numbers

| Type | What it is |
|---|---|
| `number` | a 64-bit float, as in JavaScript. The default. |
| `i32` | a 32-bit signed integer. An operation whose result does not fit traps. |
| `f32` | a 32-bit float. |

- A literal takes the type its place needs. With no context it is a `number`.
- **Two types never mix**: `<i32> + <number>` is refused. Widen with `Number(<i32>)` (exact), narrow with `toI32(<number>)` (traps unless it is a whole number in range). Comparisons across types compare true values.
- `/` on two `i32` is refused, because JavaScript gives a fraction. Write `idiv(<a>, <b>)` (truncates toward zero) or widen first. `%` on `i32` is JavaScript's remainder.
- An `f32` result must be written `Math.fround(<expr>)`, which is what JavaScript needs to round to 32 bits. `<f32> + <f32>` alone is refused, with that fix.
- `number` follows IEEE 754: `Infinity` and `NaN` exist, and `Number.isNaN(<x>)` tests for NaN.
- `Math`: `abs`, `min`, `max` (two or more arguments), `floor`, `ceil`, `trunc`, `round` (JavaScript's: halves go up, so `Math.round(-2.5)` is `-2`), `sqrt`, `sin`, `cos`, `tan`, `atan2`, `hypot`, `sign`, `PI`, and `**`. `Math.random` is refused: randomness is passed in.
- Parsing: `parseNumber(<string>): number | undefined` (prelude), for a decimal number with optional sign, fraction and exponent, no surrounding spaces. `Number(<string>)`, `parseFloat` and `parseInt` are refused because they hide failure as `NaN` or as a partial read.

## Strings

- JavaScript strings, compared with `===`. Template literals: `` `<text>${<expr>}<text>` ``. A number in a template prints as JavaScript prints it: the shortest decimal that reads back as the same number (`0.1`, `12`, `-3.5`; `-0` prints `0`; very large or small numbers use `e`). Every backend implements that exact algorithm.
- `<s>.length` counts UTF-16 code units, as in JavaScript. `for (const <ch> of <s>)` walks code points, each a string.
- Allowed: `slice`, `indexOf`, `includes`, `startsWith`, `endsWith`, `trim`, `trimStart`, `trimEnd`, `split(<string>)`, `padStart`, `padEnd`, `repeat`, `codePointAt(<i>): number | undefined`, `String.fromCodePoint(<n>)`, `<x>.toFixed(<digits>)`, `+` between two strings.
- Refused: `<s>[<i>]` (write `slice(<i>, <i> + 1)` or `codePointAt`), `charCodeAt` (it gives `NaN` past the end), regular expressions, `toUpperCase`/`toLowerCase` and `localeCompare` (they depend on the host's Unicode tables), `<string> + <number>` (use a template).

## Absence

- **One absence: `undefined`.** `null` is refused. Write an optional type `<T> | undefined`. An optional parameter is `<name>?: <T>` or has a default: `<name>: <T> = <value>`.
- A record field is always present: `{ <key>?: <T> }` is refused; write `<key>: <T> | undefined`.
- `<a>?.<field>`, `<a> ?? <fallback>`. Mixing `??` with arithmetic needs parentheses.
- Use an optional only after narrowing: `if (<x> === undefined) { return <y> }`, then `<x>` is a `<T>`. Narrowing works on fields too, since records cannot change.
- Truthiness is refused: `if (<x>)` with a non-boolean `<x>` needs `<x> !== undefined`, `<n> !== 0` or `<s> !== ""`. `!`, `&&` and `||` take booleans only.
- The non-null assertion `<x>!` is refused.

## Records, tags and unions

- A record type: `type <Name> = { <field>: <T>, <field>: <T> }`. A literal `{ <field>: <value>, … }` takes its type from where it goes; shorthand `{ <field> }` works.
- **Records cannot change.** `<r>.<field> = <v>` is refused, with the fix `<r> = { ...<r>, <field>: <v> }` (which needs `<r>` to be a `let`). JavaScript would change every alias of the object; Bench refuses rather than letting that happen.
- `===` between records is refused (JavaScript compares identity). Compare fields, or use `equal(<a>, <b>)` (prelude, compares contents).
- Tags are string literal unions: `type <Tag> = "<a>" | "<b>"`.
- A tagged union: `type <U> = { kind: "<a>", <field>: <T> } | { kind: "<b>", <field>: <T> }`, narrowed by `switch (<u>.kind)` or `if (<u>.kind === "<a>")`. A `switch` on a union must cover every case, and every `case` must end in `return`, `break` or `continue` (no fall-through).
- Tuples: `[<T>, <T>]`, destructured with `const [<a>, <b>] = <t>`.

## Lists and maps

- `<T>[]`. Literal `[<a>, <b>]`; spread `[...<xs>, <x>]`.
- **A list can change only through the variable that made it, in the function that made it, until it is passed, returned, stored or captured.** After that it is frozen. Changes: `push`, `pop` (returns `<T> | undefined`), `<xs>[<i>] = <v>`.
- `<xs>[<i>]` traps when `<i>` is out of range; `<xs>.at(<i>)` returns `<T> | undefined` (negative counts from the end).
- Allowed: `length`, `map`, `filter`, `reduce(<f>, <initial>)` (the initial value is required), `some`, `every`, `find` (`<T> | undefined`), `findIndex` and `indexOf` (`-1` when absent), `includes`, `slice`, `concat`, `flatMap`, `join`, `with(<i>, <v>)`, `toReversed`, `toSorted(<compare>)` (stable; the compare function is required), `toSpliced`, `entries()`, `Array.from({ length: <n> }, (<_>, <i>) => <value>)`.
- Refused: `sort` and `reverse` (they change the list in place; use `toSorted`, `toReversed`), `forEach` (use `for…of`), `splice`, holes, `for…in`.
- A map from keys to values: `Map<<K>, <V>>`, made with `new Map([[<k>, <v>], …])`. `get` returns `<V> | undefined`; `has`; `set` follows the rule for lists. It iterates in insertion order. Plain objects are records with fixed keys, and `<obj>[<key>]` with a computed key is refused.

## Variables and functions

- `const` and `let`. `var` is refused. Locals take their type from their value; write one when the value does not say (`let <xs>: <T>[] = []`).
- **A top-level function declares every parameter type and its return type:** `function <name>(<a>: <T>, <b>: <T> = <default>): <R> { … }`. Nothing about a function is inferred from its callers.
- Arrow functions `(<a>) => <expr>` or `(<a>) => { … }` take their parameter types from where they are passed. **A lambda may read the variables around it but never assign them.** A function can be passed as an argument and kept in a local `const`, but not stored in a record or list, or returned.
- Recursion is allowed.
- Control flow: `if`/`else`, `switch`, `for (const <x> of <xs>)`, `for (let <i> = <a>; <i> < <b>; <i>++)` (the counting form only), `while`, `break`, `continue`, `return`. The ternary `<c> ? <a> : <b>` takes a boolean.
- Equality: `===` and `!==` on numbers, strings, booleans, tags and `undefined`. `==` and `!=` are refused.

## Also refused

`class`, `this`, `new` (except `new Map`), prototypes, `throw` and `try`, `delete`, `in`, `typeof`, `instanceof`, `any`, `as` casts, getters and setters, generators, `async`, labels, `arguments`, `Date`, `Math.random`, `JSON`, `console`, and every global not listed here.

# What a lambda may use

Read this when a lambda or a top-level helper is refused for a name or a construct you expected to work, or when your spec limits what a lambda may write.

## Free names

A lambda sees only:

- its own parameters and locals,
- the Dialect's globals, intrinsics and library,
- the Program's `.fn` and `.const` units, and `$`,
- the file's top-level `const` arrows and plain data.

Nothing else is free, not even `Math` or `NaN` unless the Dialect declares it (B008).

**A handle** is a parameter or global of object type (`p`, `$`). It is used only as `h.member`, `h.method(…)`, `h(…)` when callable, or passed whole as any call's argument. A callable one is only called. Anything else (`const q = p`) is L018. There is no option to forbid passing a handle whole.

## The Runtime Subset

Allowed: `const`/`let` (destructuring too), numbers, strings (see **What a string can do**, below), booleans, `null`, array and object literals (an array may spread lists: `[x, ...a, ...b]` is a list whose max is the sum of the parts' maxes), arithmetic (`**` too), comparisons, `&& || !`, `??` (`<a> ?? <b>`: `<a>` must be possibly empty, an item of a list or an optional; a present 0 stays 0), bitwise operators, `if`, ternaries, `for…of` over a list, counted loops `for (let i = 0; i < n; i++)`, and calls to the free names above. A counted loop starts at an integer (`0.5` is L007), and `n` is a constant, a list's length (`<list>.length`, on every list in every Dialect) or a size (a member `{ value: "f64", size: true }`). `break` and `continue` exist, in both tiers, in any loop. Inside `for (let i = 0; i < <list>.length; i++)`, on a list that is a parameter or a local, `<list>[i]` is not empty and needs no check, and neither is a `const` bound to it (`const <item> = <list>[i];`); any other index of it still may be. That holds only while nothing in the body can shorten the list or move the counter. These end it: assigning `<list>` or `i` (`<list> = …`, `i++`), a `pop` on any list (it may be this one under another name), and a call to a helper or method handed a list the lambda can change (a growable list or a struct holding one), even an unrelated list: the callee could pop this one through an alias, so the check is by type, not by what the callee does. A `push` on any list (this one too), a store `<xs>[k] = …` on any list and a call handed only read-only lists do not end it. When it ends, read with `<list>[i] ?? <default>` or `const <item> = <list>[i]; if (<item> == null) continue;`.

Not allowed: `while`, `new`, `this`, `async`, template literals, `?.`, spread outside an array literal (inside one, `[...a, ...b]` concatenates lists), and closures that escape.

The subset is wider than many specs want, and no option narrows it. A local or parameter may shadow a Dialect name (`const Math = 1` inside a lambda passes). If your spec refuses any of these, report it as a gap.

`==` is not refused; it prints an `S…` line that is advice, not an error.

## What a string can do

A string is a value to pass, compare and return. To read its characters you copy them out as numbers, which only a slot that declares `tier: "cpu"` can do; in a Bench slot a read is `L012` (a Bench lambda may still pass, compare, concatenate and return strings).

| Written | Result |
|---|---|
| a string literal; `<s> === <t>`, `<s> !== <t>`; `<s> < <t>`; `<s> + <t>`; a `str` in a list literal, or a ternary's result | accepted in both tiers |
| `<s>.utf16Codes()` | CPU tier only: `<s>`'s UTF-16 code units as a read-only list of the Dialect's numbers (`f64` unless it declares `f32`), one item per unit; a character above U+FFFF is two items. Costs one cell per unit |
| `fromUtf16Codes(<xs>, <a>, <b>)` | CPU tier only: the string of `<xs>[<a>]` up to but not including `<xs>[<b>]`. `<xs>` is any list of the Dialect's numbers; `<b>` may be left out (to the end). Each item is taken as JavaScript's `String.fromCharCode` takes it, to an unsigned 16-bit integer (`65 + 65536` is `65`; `-1` is `65535`; `NaN` is `0`), so it never fails. A range that is not `0 <= <a> <= <b> <= <xs>.length` is a trap, kind `index`. Costs one cell per unit made. Written with no declaration, like `Math`; a Dialect's own function of that name wins |
| `<s>.length`, `<s>.charCodeAt(<i>)`, `<s>.slice(…)`, any other string method | `L002`: `str` has no member. Copy the codes and read the list: `<codes>.length`, `<codes>[<i>]` |
| `<s>[<i>]` | `L009`: a dynamic property name cannot be checked |

The codes list is read-only, so it cannot be pushed to (`L020`); copy it first (`[...<codes>]`) to change it. A counted loop `for (let i = 0; i < <codes>.length; i++)` reads `<codes>[i]` with no check, as for any list; any other read of it is possibly empty and needs `?? <default>`. A comparison (`<`, `<=`, `>`, `>=`, `===`, `!==`) of two plain strings costs one extra step per 256 units of the shorter (an enum or a literal as one side costs none), so scanning strings of thousands of units by comparison is metered like any loop. A lone surrogate is a legal value. `===` compares by code unit and does not normalize; `<` orders by code unit, which is not code-point order for characters above U+FFFF. A text file's first unit may be U+FEFF (the decoder keeps a byte-order mark): skip it.

A list that grows is the other half of such code. `const <xs> = []; <xs>.push(<v>)` is `L012` in a Bench slot (an empty array literal has no item type, and a list filled at run time is the CPU tier's) and is accepted in a CPU-tier slot, as is a `while` loop (`S101` in Bench). A literal list (`[1, 2]`) and its `length` are fine in both. **A list of lists, or a list that holds a list, is typed by what is pushed first:** an arena's list (the nodes of a tree held as one list of records, children as indexes) must be typed by a first push of a non-empty value, either a record whose list field has an item (`<g>.push({ kids: [<first item>] })`) or a typed growable list; `<g>.push([])` as the first push is `L003`, because the inner list would take its type from the outer one and the outer from it. Push an empty list only once the outer list has its item type.

**A parser's helpers can share one list.** The lambda that makes it owns it: `const <xs> = [];` (or `[<first item>]`) there, and `<helper>(<xs>, …)` for any helper whose parameter pushes, pops or stores into the list (directly, or by handing it to another helper that does). The list is then growable, with no push of the lambda's own. A name that is only read by the helper leaves a literal read-only. An empty `[]` gets its item type from the first push onto it anywhere: in the lambda, in a helper it is handed to (however many helpers deep: a helper that only hands the list on has the item type of the push below it, and a helper may read the list before its own push), or in a line later in the source than a read of it (a loop that reads what it later pushes); with no push at all it is `L003`. What is not followed: a list reached through an alias or held in a record handed to a helper does not make the original growable. A growable list, or a record holding one, returned from a helper is accepted where a bounded list is declared (a slot's result), and traps if it is longer, exactly as when built in the lambda; it crosses record fields, not a list's items. A first push of a string literal types the list `str` (so a later push of any other string joins); so does a string literal in a record field of a list the lambda grows, or of a `let` (`let <r> = { <field>: "" }` then `<r> = { <field>: <any str> }`), where the field is `str`, not the literal.
## Top-level helpers and constants

A Program file may declare, at the top level:

- **a helper**: an arrow its own `const` writes, or a `function name(a) {…}`, which is the same thing. Lambdas may call it.
- **a constant**: plain data. Lambdas may read it.

Rules:

- **Intrinsics exist only inside lambdas.** `const START = dayOf(2026, 1, 1)` fails when the file loads.
- A helper made by another function (`const f = make(3)`) is B012.
- A name declared only inside build-time code, another lambda's parameter, or both at the top level and again below it (in build-time code or a helper; never a lambda's own parameter), is B013 when a lambda reads it.
- **A name may mean one thing only:** a top-level binding named like a Dialect name, a library entry or a `.fn` is B002.

## How helpers are typed

Library entries and helpers have no declared types. **Each parameter takes the one type every call passes;** two types (`id(1)` beside `id(p.vel)`) is L014. A Library entry called with the wrong type is reported inside the entry, at your Dialect file. An operation that must check its arguments belongs in `intrinsics`.

A helper nobody calls is skipped unless the Dialect says `helpers: { check: "all" }`. That checks an uncalled helper's effects, recursion and syntax, but **not what it does through its untyped parameters**: `(p) => { p.kill(); }` passes when nothing calls it, because `p` has no type.

## A lambda slot takes more than an arrow

`lambda(convention)` accepts an arrow written in place, the name of a top-level helper, or the arrow's source as a string. The record holds the source text in every case. There is no option to require an arrow written in place.

By name, a slot takes only a helper written as an arrow: `const <name> = (…) => …` passed as `.<slot>(<name>)` works. A `function <name>(…) {…}` declaration is a helper too (a lambda may call it), but passed by name to a slot it is `B007` ("a function expression is not a Runtime Lambda"), because the slot reads the function's own text, which is not an arrow. Write the slot's argument as an arrow that calls it, `.<slot>((<a>) => <name>(<a>))`, or declare the helper as a `const` arrow.

A `push` is a statement. Used as a value (an arrow's expression body `(xs, v) => xs.push(v)`, `return xs.push(v)`, `const n = xs.push(v)`) it is `L012`; write `xs.push(v);` and then read `xs.length` on the next line.

# Report: a language for the page of a tool

## 1. Difficulty

3 of 5: the kit's named-thing pattern was enough for the panels, but the nested arrangement needed the draft's shapes, and three of the five refusals needed a root `check` I had to write by hand.

## 2. How I wrote the structure

**A mix.** Panels are named things: each is declared once with `name("panel")` in a slot, `.panel("editor", { kind, title })`, so the Program's panels have one name each and a `ref` can point at them. The arrangement is a nested value, written in the draft's shapes, because an arrangement can hold arrangements to any depth and the kit's named-thing pattern has no way to say "a list of things that are each a row, a column, or tabs, which hold more of the same".

What I tried first: all named things. Each arrangement would be a `.row("r1", …)` declaration that names its children by `ref`. I dropped it because the share of each child then sits in a separate declaration from the child, and "placed nowhere" and "placed twice" were about the same reference, so the Program had to say everything twice. A nested value keeps one thing's share and its place in one written piece.

The shapes are (in `lang.grammar.js`):
- `show`: `{ panel: ref("panel") }`, called `show("editor")`.
- `row`, `column`, `tabs`: each `{ <kind>: listOf("sized") }`, called with `...` rest, so `row(a, b)`.
- `sized`: `{ share: number above 0, what: "place" }`, called `sized(share, what)`, so every thing has its share.
- `place`: `oneOf("show", "row", "column", "tabs")`.

The root slot `layout` takes `data("place")` once. Each kind of arrangement has a key of its own, so the record tells them apart without a `kind` field. The panel's own `kind` is one of an `enumOf` of the five names in the task.

I used no `depth` option: the task says "to any depth a person needs", so nothing caps it.

## 3. Which spelling of a nested value

**Calls.** The Program writes `row(sized(1, show("editor")), sized(1, show("picture")))`. I chose calls because a nested literal's braces and `{ row: [ { share: 1, what: { panel: "editor" } } ] }` nest deeper than the call form and are harder for a small model to balance. The calls are exported by `export const { show, row, column, tabs, sized } = page.shapes;`, which the draft says the Grammar file exports. The record is the same as the literal would be, so my check reads the one tree either way.

I did not mix the two spellings in any Program.

## 4. Where the draft or the pages made me guess

- **`draft-api.md`, "A call for a named shape":** "A named shape that is an object may also be given a call". I gave calls to `show`, `row`, `column`, `tabs` and `sized`, each an object shape, and used them as the branches of `oneOf("show", "row", "column", "tabs")` and as `what: "place"`. The draft has no example of a call on a branch of a `oneOf`, so I assumed the call's result is the branch's value.
- **`draft-api.md`, "Shapes with a name", on stopping:** "It may hold itself only under an object key, a `listOf` or a `recordOf`". My `sized` holds `place` under the object key `what`, and `place` holds `sized` under `listOf` (in `row`). I read the rule as allowing this because `place` stops at `show`. The page's rows-and-columns example only uses `listOf`, so this is a guess.
- **`API.md` ▸ `defineGrammar`, "Arguments" (`data(shape)`):** "`data("number", { above: 0 })` is positive; a value on the bound is B004". I took "a share of zero" to be refused by that B004. The page does not say what the B004 message reads, so I do not know whether it says what to write.
- **`docs/codes.md`, "Your own checks":** "`code`: one letter of your own and three digits. `B C D H J K L N P S U V W` are reserved." The page does not list the other letters. I used `A` (A001–A003) and guessed it is free.
- **`docs/codes.md`, last paragraph:** "A root check cannot point at a helper or constant … without `at` its errors land on the line that opens the Program." I pointed the empty-arrangement error at `{ slot: "layout", index: 0 }`. The page says `at` names a slot's call, so I expect it to work, but it is a guess that a root check can use `at` for its own `layout` call.
- **`docs/codes.md`:** "`ctx.error` … the code is one letter … `ctx.error` with one throws." It does not say whether `ctx.error` returns or throws for an ordinary code. I wrote the three checks as if each one records an error and the walk goes on. If it throws, the first error stops the rest of the check.
- **`docs/record.md`, "Keys":** "`name(ns)` … the value is the remaining arguments: one spec stands bare." I took `record.panel` to be `{ editor: { kind, title } }`. The page does not say what `record.panel` is when a Program declares no panel; I used `record.panel ?? {}`.
- **`API.md`, "A Program":** `export default ($) => …`. My Programs take no param, so `$` is unused. I kept the snippet's form, since the task says to write the form people will write, and did not check whether a Program with no params may leave out `$`.
- **Tabs and shares:** the task says each thing in an arrangement has a share, and tabs "one shown at a time". The page does not say what a share means for a child of tabs, so I kept the share there and did not give it a meaning.
- **Share values:** the task does not give numbers. I chose 1 for most things, 2 for the editor above the problems in Program 2 and above the tabs in Program 3, and 3 for the left column in Program 3, so the editor's column is bigger than the dial.

## 5. What I wanted to write and could not

- **A list that must not be empty.** `listOf(shape)` takes an empty list, so `row()` is a valid value. The smallest change would be a `min` on `listOf` (`listOf("sized", { min: 1 })`). I wrote the refusal in my check instead (A001).
- **Each panel at most once, as a shape.** A `ref` may repeat, and nothing in a shape says that each name is used once. A check on the root is the only way. A "linear ref" (each name used once) would let the kit say it.
- **A check error that points inside the tree.** A root check's `at` names a slot's call, not a place inside a nested value. My A001 points at the `layout` line, and its tip is the only pointer to the arrangement. The smallest change would be an `at` that takes an address into the argument (the draft's `arg.<tag>.<slot>:0.<key>[<i>]` form), for a check's error.
- **A custom message for the share.** A share of zero is refused by the kit's B004 on the `data("number", { above: 0 })`. I cannot write my own message for that bound, so "what to write" is the kit's text, not mine.
- **Tabs with no share.** I could not say that a tab's share is not used. Every child in `sized` needs one, so a tab's share is an unused number.

## 6. Mistakes refused

Each row gives the mistake from `task.md`, the Program that makes it, and what refuses it.

1. **A panel no Program declares.** `.layout(row(sized(1, show("dial"))))` where no `.panel("dial", …)` appears. The kit: `show`'s `ref("panel")` resolves within the Program, so it is a B003 ref to nothing, with a did-you-mean for a close name. Nothing of mine is needed.
2. **A panel placed twice.** `.panel("editor", …)` then `show("editor")` in two `sized` places. My check, root `check` in `lang.grammar.js`: code A003, "panel "editor" is placed 2 times", pointing at the `.panel("editor", …)` line, tip "keep one show("editor") and take the others out". The shape allows it, so the check is the only refusal.
3. **A panel placed nowhere.** `.panel("log", …)` with no `show("log")` in the layout. My check: code A002, "panel "log" is placed nowhere", pointing at `.panel("log", …)`, tip "put show("log") in the layout, inside a sized(<share>, …)".
4. **An arrangement holding nothing.** `.layout(row())`, or `tabs()` inside another. The shape accepts the empty list. My check: code A001, "layout > row() holds nothing" (the path in the message names where), pointing at the `.layout` line, tip "give it at least one sized(<share>, <place>), or take it out".
5. **A share of zero.** `sized(0, show("editor"))`. The kit: `data("number", { above: 0 })` in the shape, so the B004 is raised at the `sized` call. The kit's own wording is what it prints; I did not write a message for it.

None of these was run: nothing can be run here, so the refusals are checked by reading the kit's pages and my code, not by a build.

## Files

- `lang.dialect.js`: `defineDialect({ name: "screen-layout" })`, with no slots, state or text.
- `lang.grammar.js`: the builder `page`, root construct `screen` with the `panel` and `layout` slots, the shapes, the root check (A001–A003), and the exported calls.
- `examples/1.js`: editor left, picture right.
- `examples/2.js`: the editor with problems under it, problems and log sharing a tabs place, and a dial under the picture.
- `examples/3.js`: the path to `log` runs row > column > tabs > row (four arrangements); it uses all five kinds.
- Pages not read: `docs/kit/define/README.md`, `docs/kit/docs/effects.md`, `intrinsics.md`, `lambdas.md`, `params.md`, `state.md`, `strictness.md`. Nothing in them was needed for a language with no lambdas; the gap would show if the draft's shapes needed a rule these pages set.

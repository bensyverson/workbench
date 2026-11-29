# Report

## 1. Difficulty

2: the draft's "page of rows and columns" is close to this task, and the work left was where a share goes and writing by hand the refusals that shapes don't cover.

Nothing was run, so every file is checked by reading only.

## 2. How I wrote the structure

A mix. Panels are named things (`.panel("source", {...})`). The arrangements are one nested value (`.layout({ row: [...] })`) whose leaves refer to panels by name (`{ panel: "source" }`).

Why: panels have identity, and a misspelled one gets B003 with a did-you-mean. Arrangements have none, nobody refers to them, and naming each would add words and let a person write cycles, orphans and arrangements used twice, each needing its own check. The nesting also reads like the screen.

What I tried first (on paper): the draft's page example, where a leaf is a bare name (`"<name1>"`). A bare name has nowhere to put a share, and every panel in a row or column needs one. I could have allowed both `"source"` and `{ panel: "source", share: 3 }`, but chose one spelling: every node is an object with exactly one kind key (`panel`, `row`, `column`, `tabs`) and an optional `share`.

## 3. Which spelling of a nested value

The literal only. I declared no `call`s.

- The literal is the record, and the draft says the page can write a number back into it.
- One spelling gives a person or small model one thing to copy, with no second import or export line.
- The calls are not settled for this shape. A call returns a plain object, and the draft also says "A key the list leaves out is given in a plain object as the call's first argument". So in `row(column(a, b), c)` the first argument is a plain object that is a child, while in `row({ share: 2 }, a, b)` it is the options. The draft does not say how the kit tells them apart. Presumably by keys, but a child `{ panel: "x", share: 2 }` also has `share`.

## 4. Where the draft or the pages made me guess

1. "`call` lists the shape's keys in the order the call takes them. […] A key the list leaves out is given in a plain object as the call's first argument". The ambiguity in section 3. I avoided calls.
2. "`oneOf(\"<row>\", \"<column>\", ref(\"<ns>\"))`" and "give each a key the other lacks". Nothing says what is reported when a value fits no branch, or fits one branch except for one field. I guessed that the kind key picks the branch, so `{ panel: "edtor" }` is B003 with a did-you-mean and `{ panel: "a", share: 0 }` is B004 about the share, not "matches none of four shapes". This matters most for the refusals.
3. "an object of shapes (`\"key?\"` optional)". It does not say that an unknown key is refused. I guessed it is B004, so `{ rows: [...] }` or `{ row: [...], column: [...] }` cannot pass. If extra keys are allowed, the second one silently loses its column.
4. "**A `ref` may also sit inside a `data` shape**" and "A `ref(\"<ns>\")` inside a nested value names a `<ns>` the Program declares with a slot". I used namespace `panel`, which is also the slot's name and the leaf's key. I guessed these don't clash.
5. "A construct's `check` still runs and sees the bad value". It does not say what `record.layout` holds after a B003 or B004 inside it (absent, or as written), or whether `record.panel` is absent or `{}` with no `.panel` call. I guard for each, and skip "placed nowhere" when the layout has a node I can't read or an unknown name.
6. "`arg`: an argument's position, or a path into it". The path's syntax is not given, and the address form (`arg.<tag>.<slot>:0.<key>[<i>]`) is a different thing. I gave no `arg`, put a path of my own (`layout.row[0].column[1]`) in the message, and expect the error to land on the `.layout` call, possibly far from the node.
7. "`tip`: advice. The checker prints it on the same `fix:` line when there is no `fix`." So I never give both, and put placement advice in the message where there is a `fix` (R003).
8. "The kit refuses any value past 64 levels of named shapes". It is unclear whether `cell` then `row` counts as one level or two. If two, my split into named shapes allows about 32 arrangements deep. I set no `depth`, since the task says "any depth a person needs".
9. "`<node>: <shape>, // any shape`". I assumed `share`, a `data(...)` held in a `const`, may be reused inside several shapes. The "may not hold itself" and `const` warnings are about recursion and Program values, not this.
10. "`shapes: { // each key is a shape name`". I assumed the shape names `row`, `column` and `tabs` may equal the object keys inside them, as a string is a shape name only where a shape is expected.

Decisions of my own, where the task was silent:

- A share left out is 1. The kit adds no default to the record, so whatever draws the screen must apply it.
- A share on a tab, or on the whole layout, is refused (R004), because nothing would read it. This reads "each thing in it has a share of the room" as not applying to tabs, which each get the whole place.
- A lone panel as the whole layout is allowed, as are tabs, a row or a column of one thing.
- "Problems under the editor, sharing their place with the log" is a column of the editor over tabs of problems and log.
- There is no stage or UI: the task asks for the Dialect, Grammar and Programs.

## 5. What I wanted to write and could not

- **A list that holds at least one thing.** `rest(spec, { min: 1 })` exists for arguments, but I found nothing like it for `listOf`. R002 does it by walking the tree. Smallest change: `listOf(shape, { min: 1 })`.
- **"Every declared name is used exactly once."** R001 and R003 are about 20 lines that many tree languages would repeat. Smallest change: an option such as "each once" on a `ref` namespace.
- **Visiting a nested value.** My check re-derives which node is which and guards against malformed ones. A kit walker giving each node, its shape name, its parent and its address would remove that.
- **An error at a node.** I wanted `ctx.error` to point at the nested node (see guess 6).
- **My own words on a bound.** The share's `above: 0` is the kit's message, which I can't read or change.
- **A share only where it means something.** Refusing it in tabs by shape would need a second copy of all four node shapes, so it is a check.

## 6. Mistakes refused

| Mistake | How | What it says |
|---|---|---|
| A panel no Program declares | The draft's rules: `ref("panel")` in the leaf | B003 with a did-you-mean (kit's wording) |
| A panel placed twice | My check, R001 | Names the panel and both places; says to keep one |
| A panel placed nowhere | My check, R003, at its `.panel` call | Says to add it to a row, column or tabs, or remove it; `fix: write { panel: "<name>" }` |
| An arrangement holding nothing | My check, R002 (`listOf` allows empty, and the draft relies on that to stop) | Names the kind and place; says what to write in it |
| A share of zero | The kit: `data("number", { above: 0 })` | B004 (kit's wording; I can't confirm it says what to write) |

Also refused: a share on a tab or the whole screen (R004); a panel declared twice (B002); an unknown kind (B004); no `.layout` (B005); two `.layout` calls (B006).

I did not write and run one broken Program per mistake, because nothing can be run.

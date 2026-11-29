# Report

Nothing was run. Every claim about behaviour below comes from reading the pages and the draft.

## 1. Difficulty

2: the draft's "document of boxes" is almost the whole language, but `task.md`'s body page conflicts with its "flow held by two boxes" mistake, and I had to design around that.

## 2. How I wrote the structure

**A nested value**, with styles and flows as named things it refers to: `.style(name, {...})`, `.flow(name)` and one `.layout({...})` tree of a single shape `box`.

- Boxes are a tree: each has one parent and nothing else points at it. With named boxes and refs I would have had to write checks for cycles, orphans and a box placed twice, and a reader would have to rebuild the page from a flat list. I considered that first, because it is what the kit's pages teach, and dropped it before writing any file.
- Styles and flows are shared and used from several places, so they are named and `ref`ed. A typo is then the kit's B003.
- `box` is one shape with optional `flow`, `continues`, `across` and `down`, and a root check requires exactly one. A `oneOf` of three box shapes would refuse "flow and boxes" by shape alone, but the message would be the kit's generic B004, and I could not make it say what to write.

**The conflict in the task.** The body page is "two columns of the body flow", and "a flow held by two boxes" is a mistake. I decided that `flow:` is the one box that holds a flow (where its text starts) and `continues:` is a later box, in reading order, that carries the same text on. Two `flow:` of one name are still refused. This is my reading, not something `task.md` says. If a flow may in truth be in one box only, then program 2 cannot be written as described.

## 3. Which spelling of a nested value

**The literal only**; I declared no `call`.

- `share`, `across` and `down` stay visible at every level. In a positional call, `box(1, ...)` does not say what the `1` is.
- A call takes one `"...<key>"` list, and my shape has two (`across` and `down`). Calls would have meant splitting `box` into several shapes, which loses the check messages above.
- The draft says the page can write values back into a literal written at the call, so each Program writes its tree there, with no `const` or helper.

## 4. Where the draft or the pages made me guess

- **A decl slot that is only a name.** `.flow("body")` is `args: [name("flow")]`. record.md says "The value is the remaining arguments: one spec stands bare, ... two or more specs give a list in order", and says nothing of zero specs. I assumed it is allowed and only read `Object.keys(record.flow ?? {})`.
- **A slot never called.** "Children are a list ... and an empty list when there are none" covers children only. I assumed a name-keyed slot with no calls may be absent, hence `?? {}`.
- **Unknown keys in a shape.** "an object of shapes (`"key?"` optional)" does not say that an extra key (`colums:`) is B004. I assumed it is. If it is not, a box with a misspelt `across` gets only my G002.
- **Bounds inside a named shape.** The draft shows `data("number", { min: <min> })` inside a shape; I used `above: 0` there, as API.md allows "inside a shape".
- **Root check after a B003 or B004.** record.md says "A construct's `check` still runs and sees the bad value", so my walk guards against non-objects and non-arrays. For an unknown flow name I stay silent and skip G007. Whether a `ref` that fails to resolve stays in the record as written is not said; I assumed it does.
- **Where a check error lands inside a nested value.** `at` takes "`{ slot: "<slot>", name: "<declared name>" }`" or an `index`, so it reaches a call, not a box. The draft's address (`arg.<tag>.<slot>:0.<key>[<i>]...`) is for editing, and nothing says `ctx.error` accepts it. codes.md says `arg` may be "a path into it", but gives no form for the path and describes it with slot arguments. I put the path (`layout.down[1].across[0]`) in the message.
- **Names across namespaces.** API.md says a name "is unique across the **whole Program**", names.md says "A namespace spans the whole Program". It is unclear whether a style and a flow may both be called `body`. My examples never share a name.
- **Shape name and slot names.** The draft limits shape names only against the kit's shape names. I assumed a shape `box` beside slots `style`, `flow` and `layout` is fine, and that `style` and `flow` are free slot names.
- **Data-only Dialect with shapes.** Assumed `defineDialect({ name })` works with a Grammar that has `shapes`.
- **Depth.** I declared no `depth`, since the task says any depth a person needs. The draft's "The kit refuses any value past 64 levels of named shapes" is the only limit.
- **Units.** The task gives none for margin and leading; they are bare numbers (points in my head).
- **The top box** has a `share` like any other, though it has no siblings. I kept one box shape rather than a second one for the root.

## 5. What I wanted to write and could not

- A check error pointing at the offending box's own line in the nested literal. Every G001 to G006 error lands on the `.layout(` call. The smallest change would be for `ctx.error`'s `at` to take a path into a nested value.
- My own message or tip for a shape bound (`share: 0`) or a failed `oneOf`. The smallest change would be an optional message or tip on `data("number", { above: 0 })`.
- "Exactly one of these keys" in the shape itself, with a message of mine. I wrote it as a check instead.
- A call spelling for a shape with two alternative lists. I did not need it with the literal.

## 6. Mistakes refused

| Mistake | How |
|---|---|
| A style no Program declares | Kit and draft: `ref("style")` inside the nested value is B003 with a did-you-mean. |
| A flow no Program declares | The same, on `flow:` and `continues:` (`ref("flow")`). |
| A flow held by two boxes | My check, G005: two `flow:` of one name; the tip says to write `continues:` or declare another flow. |
| A flow held by no box | My check, G007, at the `.flow(...)` call. It is skipped while any flow name is unknown, so a typo is reported once. |
| A box with both a flow and other boxes | My check, G001; it also covers `continues:` beside `across:` or `down:`. |
| A share of zero | The kit's bound: `data("number", { above: 0 })` is B004 naming the place and the bound. The wording is the kit's, so I cannot confirm it says what to write beyond that. The same bound covers margin and leading. |

Also refused, beyond the list: a box that holds nothing (G002), two of the content keys together (G003), an empty `across` or `down` (G004), and `continues:` with no earlier `flow:` (G006).

I did not prove any refusal by running it (R3).

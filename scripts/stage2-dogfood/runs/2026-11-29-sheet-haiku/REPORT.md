# REPORT: the sheet language (on paper, nothing run)

## 1. Difficulty

3 of 5. The Dialect is trivial and the three Programs are short, but the nested box tree, its refusals and the size check had to be pieced together from three pages (API.md, the draft, record.md) and I could not run any of it.

## 2. Programs and handles

- **Faces are Programs, not names.** `face` takes `program("typeface")` (`lang.grammar.js`, slot `face`). Each example opens `face("…")…` in a `const` and hands it over with `.face(<const>)`. Nothing is written as the text of a face.
- **A box names its face by the value.** `text: { face: serif, … }` uses `ref("typeface")` inside the `box` shape, as the draft's "Inside a shape, `ref("<ns>")` … takes the Program" describes. Its record form is the face's name, which the check reads.
- **Views are handles.** `view: head.view.specimen` (and `.view.glyphs` in example 3). The shape is `"view?": handle("view", { of: "typeface" })`. The kit checks the member; nothing is written as text like `"Head.view.specimen"`.
- **Not used:** any `name` for a face inside a box, and any string for a view. I did not need a text fallback anywhere.

## 3. Structure and spelling

- **Nested value, as a literal.** The sheet's page is one `box` value written in the call, `.page({ size, margin?, text? | view? | across? | down? })`. The shape is `shapes.box`, which holds itself under `listOf("box")` in `across` and `down`, so it can stop (an empty list is allowed by `listOf`, and a leaf stops the recursion).
- **Why a literal, and what I tried first.** I first considered the draft's calls form (`box(size, …, box(…))`). The `call` rule puts a plain object first and a child after it, so a box with a size object, an optional margin and a content key would need the `call` list to name every key in order, and a text box's `{ face, points, words }` would still have to be an object inside the call. The literal keeps every key named, reads like the page's own example, and makes the depth and the address obvious (`arg.<name>.page:0.down[1].across[0]`, in the draft's address form). I did not try the calls form against a real kit, so this is a judgement.
- **One content key per box, checked, not shaped.** Text, view, across and down are all optional keys in one shape. A `oneOf` of branches would have made "both text and boxes" a generic B004, with no message saying what to write, so the page's `check` refuses it with `M002`.
- **Names.** Dialect `sheet`, builder `sheet`, root construct `sheet`, shape `box`, slots `face` and `page`, namespace `typeface`, faces `Serif`, `Head`, `Body`.

## 4. Where the draft or the pages made me guess

1. **Box size units.** `task.md` says "a box has a size" but gives no unit. I chose millimeters (`size: { width, height }`, each `above: 0`), the same unit as margins.
2. **Margin of zero.** I read "a margin below zero" as refused by `data("number", { min: 0 })`, so 0 is allowed. The draft says `min` "allows its own value".
3. **A box with no content is refused** (`M003`). The task lists only "a box of boxes holding nothing"; I extended it to a box holding nothing at all. This is my decision.
4. **Face sizes come from the held Program's `record.sizes`.** The Dialect page and draft do not say the record key of a face's `.sizes(…)` call. record.md's rule for a `once` decl slot with two arguments suggests `[smallest, largest]`, but the face language's own Grammar is not on these pages, so I guessed the key `sizes` and the pair order.
5. **`required: true` on a decl slot with no `once`** I read as "at least one call" (B005). The pages say "a required slot … missing", and do not say how many calls count.
6. **`ctx.programs[<name>]`.** The draft says `ctx.programs.<part>` and that a Program's record form is its name. I took the face's name as the key. The draft's `ctx.programs[<h>.part]` form suggests this, but I did not see it written for a Program ref.
7. **`view` handles with an unknown member.** The draft says "A member the part's Dialect does not declare: B003, with a did-you-mean". I assumed `head.view.bogus` yields a handle the kit can check, rather than `undefined`. The API page does not say whether `.view.<name>` is a lookup that returns a handle for any name.
8. **Error argument.** `ctx.error(…, { arg: 0 })` is the only argument I used. The page says `arg` may be "a path into it" but gives no path syntax, so I did not use a path. Because the box is literal, a check error points at the page's call line only, not at the box. The draft's "points at that node's call" applies to calls only.
9. **Codes.** I used `M001`–`M003`. The letters `B C D H J K L N P S U V W` are reserved; `M` is not listed as kit-kept.

## 5. What a check of mine needed from a held Program, and whether it could read it

- **Needed:** the face's declared size range (the `M001` check) from `ctx.programs[<face name>].record.sizes`.
- **Could read it:** not verified. The draft says `ctx.programs.<part>.record` is the built record, but the face's own record keys are on the face language's pages, which are not in this kit or on my list of pages to read. So I could only guess the key and the order (see section 4, item 4). If the face language's `sizes` is not a `[smallest, largest]` pair under `record.sizes`, the check throws, and I could not find out here.
- **Not needed:** `ctx.programs` for the view and face-membership refusals, since those are the kit's.

## 6. What I wanted to write and could not

- **A list with a minimum.** I wanted `across` and `down` to require at least one box in the shape itself. `listOf` takes no `min`, and `rest(…, { min })` is for decl slots only, so this is a check (`M003`).
- **A "both" refusal with its own message in the shape.** A `oneOf` of text, view, and boxes branches would refuse "both" with the kit's own B004 text, which I could not see. So the refusal is a check (`M002`).
- **A point at the box in a literal.** I wanted the error to point at the box that is wrong. A literal nested value has no call of its own (the draft's per-node pointer is for calls), so the message names the path (`page.down[1].across[0]`) and the error lands on the `page(…)` call.
- **A relation between parent and children sizes** (children fit in the parent). I did not need it for the three Programs, and I did not write it.
- **Faces by name in text, the way a person would type it.** The draft refuses `"<part>"` in a `ref` position (B004), so the face has to be written as its value.

## 7. Mistakes refused

I did not write refusal Programs (nothing can run, and the hand-in list has none). Each row says how the language would refuse the mistake, by the kit, the draft, or a check of mine.

| Mistake (task.md) | How it is refused |
|---|---|
| Text set in a face the sheet does not hold | `ref("typeface")` in the `box` shape: a Program value the sheet does not hold is B003 (draft: "A Program this one does not hold in <ns>: B003"). If the face is opened but never handed to `.face(…)`, the kit's B016 applies. I did not verify which of the two a value that is only in a box produces. |
| A view the face does not have | `handle("view", { of: "typeface" })`: the kit checks the member, B003 with a did-you-mean and the members the face has. Relies on guess 7 above. |
| Text at a size outside the face's sizes | My check `M001` in the `page` slot: names the box's path, the points, the face's name and its range, with the tip "set the text at a size from <smallest> to <largest> pt". Reads `record.sizes` (guess 4, not verified). |
| A box that holds both text and boxes | My check `M002`: names the path and says "A box holds one or the other." Also `M002` for a box that lays boxes both across and down. |
| A box of boxes holding nothing | My check `M003`: an empty `across` or `down` list, and a box with no content at all. The shape allows the empty list (`listOf` may be empty), so this is the check's job. |
| A margin below zero | The kit: `data("number", { min: 0 })` refuses a value below 0 with B004 (the kit's message; I did not see its wording). |

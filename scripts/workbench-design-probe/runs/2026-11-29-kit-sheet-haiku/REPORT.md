# Report: the sheet language

## 1. Difficulty

**2 of 5.** The kit covered almost everything the sheet language needs: a data-only Dialect, named recursive shapes for the box tree, and `ref(…, { use: "once" })` for the one-box rule on stories. The one thing I could not state in the shape itself (see the box content check under Decisions) took a small check of my own.

## 2. The design in ten lines

1. `client.dialect.js` is `defineDialect({ name: "sheet" })`: no lambdas, no run, no state.
2. `size` (once, required) takes `{ width, height }` in millimeters, each above zero.
3. `style` is named (`name("style")`) and holds `{ family, size, weight }`; `size` is above zero.
4. `story` is named (`name("story")`) and holds `{ style: ref("style"), text }`, so a story names the style it is set in.
5. `page` (once, required) takes one `box`, the root of the sheet.
6. `box` is a named shape: `share`, `margin`, and at most one of `across` or `down` (a list of boxes), `story` (`ref("story", { use: "once" })`) or `rule` (a thickness). A box with none of these is a spacer.
7. `box` holds itself through `across` and `down`, so it nests to any depth; the kit's ceiling of 64 is the only limit.
8. The kit refuses: undeclared styles and stories (B003), a story in two boxes (B018), a story in none (B019), a share or size at or below zero (B004), a margin below zero (B004), duplicate names (B002), a missing size or page (B005).
9. A check on `page` (via `ctx.nodes`) refuses a box that holds two of story, rule, across or down (X001), an empty row or column (X002), and a nested box with no share (X003).
10. Six example Programs in `examples/`; examples 1–5 check clean, example 6 checks clean with a `// REFUSED:` comment for the part the language cannot say.

## 3. Per client

1. **Flyer**: fits.
2. **Menu**: fits (title, a thin rule under it, three columns each holding one story).
3. **Form**: fits (eight label rows beside spacers, then a footer; built with a build-time loop).
4. **Label sheet**: fits, with a decision on the repeated text (see Decisions). The grid is three across and four down; each cell is a margin box holding a two-line box.
5. **Newsletter**: fits. The deepest story sits six boxes down (page, across, margin box, across, margin cell, story box), with five styles and seven stories.
6. **Ticket (own sheet)**: partly fits. The stub, the vertical rule in a row, and the event fit. Refused: a story that runs on from one box into another. A story is poured into exactly one box, and there is no way to say "continues in".

## 4. Decisions

- **Stories name their style**, not the box. The task says "text is set in a style" without saying where the style is named. Passed over: a style on the box, which would let one story be set in two styles at different boxes.
- **Box content is four optional keys, checked by a check, not a `oneOf`.** Passed over: a `oneOf` of content shapes. A value that fits none of the forms gets the kit's "fits none of its forms; nearest: …" message, which does not say what to write. With optional keys, my check can say "a box holds boxes, or one story, or one rule, or nothing". The cost is that X001 is my code rather than the kit's.
- **Empty row or column (X002)** is a check, not `listOf(…, { min: 1 })`, for the same reason: the message.
- **`share` is required on boxes inside another box (X003), not at the top.** The same `box` shape serves both, so the kit cannot say "required below the top". The check uses `node.parent !== null`.
- **Label sheet, repeated text.** A story goes in exactly one box, so the 12 labels each have their own two stories (name and address). I used a mail-merge record per label: the layout repeats, the text does not. If the text were literally the same in all 12 cells, the language cannot say it; see Gaps.
- **Rules are boxes with a `rule` key.** A rule's direction is not declared: a rule in a `down` list is a horizontal line, in an `across` list a vertical one. I did not add an orientation key, since the task did not ask for one.
- **Build-time loops in the form (example 3) and label sheet (example 4).** The Program is plain JavaScript run at build time, so loops over the eight labels and the twelve people are legal. The rows are plain data.
- **No `text` or Dialect state.** The sheet has no screen, so `defineDialect` takes only `name`, as the docs say for a data-only language.
- **Size is once and required.** A sheet with no size is not a sheet; the kit's B005 says so.

## 5. Where the documentation misled me

Nothing I used turned out wrong. Two places were unclear:

- The tree-check helper is described as: *"A check over a nested value (provisional: [the tree helpers draft](../project/2026-11-29-tree-helpers-draft.md))"*. That link is not in this folder, so I could not read the draft. I used `ctx.nodes` as the page describes it, and it worked for the three checks I needed, but I cannot tell from here which parts are settled.
- No other passage misled me. The `use` rule (*"`ref("<ns>", { use: "once" })`, at the top of an argument or anywhere in a shape"*) held for `box`, and the B018 and B019 messages matched the Program-wide count the namespace docs describe.

## 6. What I guessed

- **Units.** Size, margin and rule are in millimeters; a style's size is in points, as the task says only for size. The kit's numbers have no unit, so this lives in my field names and the notes, not in the language.
- **Weight** is a free `string`. The task gives no set of weights, and I did not invent one for `enumOf`.
- **Rule thickness** is in millimeters.
- **Sheet size and style size** must be above zero: the task refuses point size at or below zero, and I applied the same to sheet size.
- **The root box needs no share.** The task says "a box inside another has a share"; the root is not inside another.
- **The label sheet's text** is distinct per label, a mail-merge reading of "the same two-line layout". If the text is identical in every cell, that is the gap in Gaps item 5.
- **Example 6's refusal** is "a story that runs on from one box into another". Other choices were possible (a ticket with a fold, say); I picked this because the task asks for "one thing your language cannot say" and this one is the story rule the language is built on.
- **The continuation of example 6 is not written.** The REFUSED comment says what it would look like, but the probe that pours a story into two boxes (B018) is the one I ran for the refusal list, not this file.

## 7. Gaps

Smallest first. Each has the client that needs it and the smallest change that would let me say it.

1. **A string cannot say "not empty".** `data("string")` has no length bound. Needed by all six clients: a story with empty text is accepted. Smallest change: `data("string", { min: 1 })`, the same as the number bounds.
2. **A number has no unit.** Size, margin and rule are millimeters; style size is points. Needed by clients 1–6. Smallest change: `data("number", { unit: "mm" })` (or `"pt"`), recorded in the record and printed by the kit, so a person who writes points for a margin is refused.
3. **A shape cannot refuse one combination of keys with its own message.** I wanted "a box holds one of story, rule, across, down", and the kit only says "fits none of its forms" for a `oneOf`. Needed by clients 1–6, since box content is in every one. Smallest change: a `rejected`-style message on a key of a shape, as objects have for lambdas. I used my own check (X001) instead.
4. **A key required only below the top of an argument.** `share` is required on nested boxes and not on the root `page` box, and the same `box` shape serves both. Needed by clients 1–6. Smallest change: a shape option such as `requiredBelow: "share"`. I used my own check (X003) instead.
5. **One story in several boxes.** A story goes in exactly one box, so I cannot say "this text in 12 label cells" without 12 stories. Needed by client 4 only if the text is identical. Smallest change: `ref("story", { use: { times: <n> } })` on the box that holds it, so an exact count is checked. I did not need this for the text I wrote.
6. **The tree-check helper is provisional.** `ctx.nodes` is the only way I found to check a box against its parent. It works, but the page calls it provisional and points at a draft that is not in this folder. Needed by clients 1–6 (checks X001–X003). Smallest change: a settled, documented form of `ctx.nodes`, with its draft linked from the kit's docs.

## 8. What the core must offer

The sheet language needs nothing from the core or a package that the task did not list. A separate program draws the sheet from the record, and it needs three things from the kit that it does not get from the record alone:

- A way to walk the box tree from outside a check (what `ctx.nodes` does, but stable and not limited to a check).
- The units of each number (Gaps item 2), so it does not have to guess which numbers are millimeters.
- The rule's direction, which the drawing program must derive from its parent box. That is a fact about the layout, not about the kit.

## 9. What it cannot say

- **Units**: millimeters and points look the same to the kit (Gaps item 2).
- **An empty story**: the string has no minimum length (Gaps item 1).
- **A story that runs from one box into another**, or the same story in several boxes (Gaps item 5 and example 6).
- **Whether the text fits its box.** The language has no measuring; a story can be poured into a box too small for it and nothing refuses it.
- **A weight.** Any string is accepted as a weight (see Guesses).
- **A style that no story uses.** It is allowed; the kit does not report it.
- **A rule's orientation** is implied by its parent box, not declared.
- **A share as an absolute size.** Shares are relative within a parent, as the task says; there is no way to fix a box at 40 mm.
- **B006 (a second size) was not probed**, although the kit's `once` should refuse it. I did not run that probe.

## The refusals I proved

Each run as a one-mistake Program in `examples/`, then deleted. The check output is listed.

| Mistake | Refused by | Kit message (abridged) |
|---|---|---|
| A story that is not declared | B003 | there is no story 'ghost' — declare a story first |
| A style that is not declared | B003 | there is no style 'nope' — declare a style first |
| A story poured into two boxes | B018 | the story 'a' is used a second time; first use at line 2 |
| A story poured nowhere | B019 | the story 'lonely' is never used |
| A box holding a story and boxes | X001 (my check) | a box holds down and story together |
| A row or column holding nothing | X002 (my check) | a row or column holds nothing — write a box in it, or leave the key out for a spacer |
| A share of zero | B004 | 0 is not above 0 |
| A margin below zero | B004 | -1 is below its min, 0 |
| A point size of zero | B004 | 0 is not above 0 |
| A nested box with no share | X003 (my check) | a box inside another box has no share of its parent's room |
| No size | B005 | sheet has no size — add .size(…) |
| A duplicate style name | B002 | 's' is already declared as a style |

Not refused, from the list in the task: none. Not probed: B006 (second size).

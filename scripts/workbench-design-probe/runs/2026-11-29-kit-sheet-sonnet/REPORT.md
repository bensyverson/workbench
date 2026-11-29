# Report

## 1. Difficulty

2: named recursive shapes and `ref(…, { use: "once" })` cover the hard parts, and only the wording and line placement of some refusals fall short.

## 2. The design in ten lines

1. `defineDialect({ name: "sheet" })`: data only, with no lambdas and no run.
2. `sheet("name")`, then `.size({ width, height })` in mm (once, required).
3. `.style("name", { family, size, weight })`: size in points above 0; weight is `light`, `regular`, `medium`, `semibold`, `bold` or `black`.
4. `.story("name", "<style>", "text")`.
5. `.fill({ margin?, across? | down? })` (once, required): the sheet's top box, a nested literal.
6. A box is `{ share, margin?, <one of story | across | down | rule | spacer> }`.
7. `share` and `rule` (thickness in mm) are above 0; `margin` (mm, all four sides) is 0 or more.
8. A `rule` runs across its parent's flow: horizontal in a `down`, vertical in an `across` (a convention for the drawing program; nothing checks it).
9. `story` is `ref("story", { use: "once" })`, so the kit refuses "nowhere" and "twice".
10. Own checks: `T001`–`T004` box contents, `T005` empty family, `T006` empty story, `T007` top margin leaves no room.

## 3. Per client

1. Flyer (`examples/1.js`): fits.
2. Menu (`examples/2.js`): fits; the rule's thinness is its `rule: 0.25`, and its room is a `share`.
3. Form (`examples/3.js`): fits; the eight rows are written out.
4. Labels (`examples/4.js`): fits, with repetition handled in build-time JavaScript. One text is declared as 24 stories (`maker1`–`maker12`, `detail1`–`detail12`) and the grid is built by `map`. A tree built this way cannot be edited from a page (API.md, H011).
5. Newsletter (`examples/5.js`): fits (boxes nested more than five deep, four styles, eight stories).
6. Raffle ticket (`examples/6.js`): partly fits. It shows an upright rule and spacers that push text apart; the dashed tear line and a picture are in a `// REFUSED:` comment.

### Mistakes (R4)

Each was tried in a one-mistake or few-mistake Program, then deleted.

| Mistake | Code | What the message says to write |
|---|---|---|
| Undeclared style or story | B003 | the names that exist, with a did-you-mean |
| Story poured into two boxes | B018 | remove one use or declare another story |
| Story poured nowhere | B019 | name it in a box or remove it |
| Story and boxes in one box | T002 | move the story into its own box |
| Two other contents in one box | T002 | keep one |
| Box holding nothing | T001 | the five things it may hold |
| `across: []` or `down: []` | T003 | add a box, or `spacer: true` |
| `spacer: false` | T004 | `spacer: true` or another content |
| Share, rule, point size or sheet size of 0 or less | B004 | "give a value above 0" |
| Margin below 0 | B004 | **weak**: "-2 is below its min, 0", then "pass a value of the shape the slot declares" |
| Missing `share`, unknown key, bad weight | B004 | names the key or the allowed values; the fix line is generic |
| Top margin leaves no room | T007 | the largest margin |
| Empty family or story text | T005, T006 | what to write |
| Duplicate name; `body-text` as a name | B002, B004 | rename; use an identifier |
| Missing or second `size`/`fill`; unknown method | B005, B006, B001 | add it, remove it, or the method list |

Not refused:
- **Nested margins or rules that leave a box no room.** This depends on every ancestor's shares and rules, which is layout work. I check only the top margin.
- **Text that overflows its box.** Only the drawing program knows font metrics.
- **A declared style no story uses.** The task does not ask for it.
- **A family name that does not exist.** The task gives no list.

## 4. Decisions

- **The tree is one nested literal (named shapes).** Passed over: declaring each box by name and referring to it, which scatters the layout and invents names.
- **One `box` shape with optional content keys, plus a check.** Passed over: a `oneOf` of five box shapes. With the single shape I can word "a story and boxes" myself; a `oneOf` would answer with an unknown-key message.
- **`share` on the child.** Passed over: a list of shares on the parent, which can drift out of step with the children.
- **A separate `page` shape for the top box, with no `share` and only `across`/`down`.** The top box is inside no box. Passed over: reusing `box` with an optional share.
- **Style named by the story.** Passed over: style on the box, which would let a story's look depend on where it is poured.
- **An explicit `spacer: true`.** Passed over: treating a box with no content as a spacer, which would hide a forgotten story.
- **No empty-list `min` in the shape.** The kit's message would be "takes at least n items", and my check can say what to write.
- **Number bounds in the shape (`above`, `min`).** Passed over: hand-written checks with better wording, which would drop the bounds the kit gives a page's editor.
- **Weight as named words.** Passed over: numbers 100–900.
- **Repeated labels through plain JavaScript.** Passed over: writing 24 stories and 12 cells by hand, and adding a "repeat" construct the task's one-box rule does not call for.

## 5. Where the documentation misled me

Nothing led me to a wrong definition; the first check run was clean. One thing was weaker than I expected. docs/codes.md says "Every diagnostic carries a tip or a fix: read it before guessing." For several B004 refusals the line is `fix: pass a value of the shape the slot declares` (margin below its min, missing `share`, unknown key, bad enum value), which says nothing to write.

## 6. What I guessed

- A margin is one number for all four sides, inside the box.
- Sheet size and rule thickness must be above 0; the task states this only for point size and share.
- A rule's thickness is in mm and its direction follows its parent.
- A rule takes a `share` like any other box, so its room and its thickness are separate numbers. How the drawing program places the line in that room is not settled.
- "A row or column holding nothing" means an empty `across` or `down`.
- The top box must be an `across` or a `down`, never a lone story.
- Empty story text and an empty family are mistakes.
- One story has one style.

## 7. Gaps

Smallest first.

1. **A tip for B004 bounds and shape misfits** (any client; seen with a margin of -2). `min` gives "pass a value of the shape the slot declares", while `above` gives "give a value above 0". Smallest change: give `min`/`max` the same kind of tip, or let a shape carry its own `tip`.
2. **Own wording for B018 and B019** (all clients with stories). The messages are usable but cannot say "pour". Smallest change: `ref(ns, { use, tip })`.
3. **No cascade from a misfit** (all clients). When the top box had `share` and `story` (both refused), every correctly placed story also got B019 "never used". Smallest change: skip B019 when a call that could use the name was refused.
4. **All refusals in one pass** (client 5, the deep one). A B004 anywhere in the tree stops `ctx.nodes`, so T001–T004 appear only after it is fixed. Smallest change: give nodes for the parts that did fit.
5. **The line of a nested value** (clients 2, 3, 5). B003, B004, B018 and T00x land on the line of `.fill(`, and the writer has to follow `key 'down', item 2, …` by hand. The task asks for errors as near the mistake as possible; this is as near as the kit allows. Smallest change: report the line of the nested literal at that path.
6. **Hyphens in names** (not needed by the six; likely for print styles such as `body-text`). Smallest change: an option on `name()` to widen the shape.
7. **Reuse of a subtree with its own names** (client 4). A nested value declares nothing and fragments are not built, so twelve cells need build-time JavaScript and numbered names, and lose page editing. Smallest change: a named fragment whose story names are scoped to each placement.

## 8. What the core must offer

Nothing for checking: no lambdas, runtime or ports. For the separate drawing program, which the task excludes:
- reading the built record (`size`, `style`, `story`, `fill`);
- typeface lookup and font metrics, to set text and report overflow;
- sharing out room: how margins, shares and rules combine;
- if the kit were to draw it, Draw operations for styled, wrapped text in physical units. I did not read the Draw documentation to find out what exists.

## 9. What it cannot say

My language has none of these; they are limits of my design, not of the kit:
- pictures or logos;
- dashed, perforated or coloured rules, or any colour;
- gaps between columns, except by margins or spacers;
- different margins per side;
- fixed sizes in mm for a box (only shares);
- text alignment, leading or italics;
- mixed styles inside one story;
- text that flows from one box to the next (the task forbids it);
- rotation, bleed, crop marks or more than one sheet;
- "this same label twelve times".

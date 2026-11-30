# Report

## Difficulty

3 of 5. Each package is easy alone; the friction was in the seams between them: a dotted input name, an edge with an anchor, and a caption that must take no press while also carrying a link.

## What I wrote and why

- `import { workbench } from "kit/workbench"` plus `face`, `layout`, `chart`, `label` by name. I dropped the template's `page` import because the press has no Controls and `page` is not used.
- `const body = face("body")…` and `const heading = face("heading")…`: two typefaces, each with one `.cut`. The opening names are the part names, and `layout`'s `role` values refer to them.
- `const sheet = layout("sheet").face(body).face(heading).page(…).text({ role, words })…`: holds both faces, sets one line in each. The part name is `sheet` (not `page`, which the draft reserves).
- `const figure = chart("figure").bars([…])` and `const caption = label("caption").words(…).source(…)`.
- `.part(…)` for all five Programs. The faces are also held by `sheet`, but the draft says a handle of a Program not handed to `.part` is B003, so I handed them over explicitly.
- `.wire(body.out.measures, sheet.in["metrics.body"])` and the same for `heading`: the layout receives each face's measurements. I used bracket form because the input is named `metrics.<face>`, with a dot, which a bare `.in.metrics.body` would read as nested access. The bracket form is borrowed from `page.out["<part>.<control>"]`; the pages give no `.in[...]` example.
- `.edge(caption.frame.card, figure.frame.plot, { scale: 1, anchor: { from: ["center", "max"], to: ["center", "max"] } })`: centers the caption along the figure's bottom edge, with its bottom on the figure's bottom, inside the 320×200 plot. Scale is 1 because both frames are pixels. The `anchor` object form is from API.md ▸ Seams; I left out `offset` because none is needed.
- `.clock("none")`: nothing animates, and every part's clock already steps only on demand, so this states the intent.
- `.show({ dir: "row", items: [...] })`: the layout's `pages` view gets share 3 (widest); beside it `tabs` of the two `specimen` views (one at a time); beside that a `stack` of the figure (bottom) and the caption (top).
- The figure's stack item has `hits: "all"`, so every press in its box lands on the figure, which is what "a person must reach every part of it" asks for. The caption's item has `hits: "none"`, so it takes no press anywhere in its box, its link included.

## Where the pages made me guess

- `refs/layout.md`: "`metrics.<face>`" as an input name. Guessed `sheet.in["metrics.body"]` (bracket form, see above).
- `refs/chart.md` has no source field, yet the caption must link to "the figure's source". I had no address. I wrote `.source("https://example.com/figure-source")` as a placeholder. It must be replaced with the real source; the chart package has no key to hold it, so the address is written twice in practice.
- `refs/face.md` and `refs/layout.md` give no value for the family name or cut weights. Guessed family `"Georgia"` (body, weight 400) and `"Helvetica"` (heading, weight 700), `slant: false` for both.
- `refs/chart.md`: the bar values `[4, 7, 5, 9]` and the caption words `"Figure 1. Four bars."` are my data. The layout words are mine too.
- `draft-api.md`, the `.edge` line: "or { scale: <n>, anchor: <anchor> }" does not say what `<anchor>` is. I took it from API.md ▸ Seams (`anchor: { from, to }`, each `"min" | "center" | "max"` or one per axis).
- `draft-api.md`, stacks: "the first at the bottom". I read the figure as the bottom view (first) and the caption as the top one.
- `draft-api.md`, `hits`: the pages say a view's default is `"marked"` but not what the figure's default is in a stack. I set `"all"` explicitly on the figure rather than rely on the default.
- `draft-api.md` says the workbench's `.part` must name every Program with a handle. It also says a Program held by another is fine for B020. Did both: held by `sheet`, and `.part`ed.
- `draft-api.md`, "The file's Program is the one it returns": the file's `($) =>` takes `$`, which is unused. I kept the template's signature.
- `draft-api.md` names `compose/README.md` for the `.edge` details and layout. That page was not given to me, so I did not follow it; `API.md`'s Seams section covered what I needed.

## What I wrote as text

- The caption's words, the layout's two lines, the figure's bar values and the family names: data, all as text, because the press has no other place for them.
- The source address: text. The kit has no handle for a web address, and `label` takes it as a string.
- The page-tree roles `"body"` and `"heading"` in `layout`'s `.text({ role })`: text, because the draft says `role` is a face's name in this file, with no handle form.

## What I wanted to write and could not

- **A link that can be followed on a caption that takes no press.** The task asks for two things that cannot both hold in the kit: the caption links to the source, and the caption takes no press anywhere in its box, its link included. With `hits: "none"` the link is in the markup but a press reaches the figure beneath, so the link cannot be opened by pointer. I wrote the task's version (no press), and the link is unreachable. Smallest change that would let me say it: `hits: "link"`, or a per-element `hits` that lets one marked element (a link) take the press.
- **The figure's source in the chart.** I wanted the figure to carry its source, so the caption could take it from the figure. The chart has no source key, so I wrote the address on the label. A `.source` on the chart, or a way for a wire to pass it, would remove the duplication.
- **A dotted input handle.** `.in.metrics.body` is not writable as a handle; the bracket form is a guess.
- **`offset` beside `anchor` in `.edge`.** The draft's signature shows `offset` only with `scale`. Not needed here, but I could not tell from the draft whether it may sit beside `anchor`.

## Who is in control

- **The person can rewrite the file.** Dragging a bar on the figure writes the new number into `figure`'s `.bars([...])` in `workbench.js`. Dragging a split or tab in the page writes `share` values back into the `.show({...})` literal. Nothing states either in the file itself.
- **The caption's link.** Anyone who edits the caption's `hits: "none"` to the default `"marked"` gives the link (and the caption's box) the press, which breaks the "no press in the caption" requirement. One line decides it.
- **The figure takes every press in its box** because of my `hits: "all"`. A person who clicks where a bar is not will get the figure, not the page beneath it, so nothing beneath the figure can be reached through it. Changing that to `"marked"` would let presses on unmarked figure area fall through to the page, which has nothing beneath it, so the effect is the same for this press.
- **The run.** `.clock("none")` means the run steps only when an input arrives. Nothing in the file starts a run; the host decides when the first step happens. I did not verify that a non-animating workbench with no inputs plays cleanly.
- **Not run.** `kit/workbench` is not built, and `check.sh` reads files only. Nothing here was executed; all of the above is by reading the pages.

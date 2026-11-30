# REPORT

## Difficulty

3. The wiring, the stack and the page tree were each direct from the pages, but two things were not checkable with the tools here: where the caption lands (the anchor's offset is never printed), and which face sets which line.

## What I wrote and why

- `import { workbench } from "kit/workbench";` and `import { layout } from "layout";` `face`, `chart`, `label`: the file imports the kit's workbench and the four packages by name, and nothing else. I did not import `page`, since no Control is wired.
- `const body = face("body").family("Times").cut({ weight: 400, slant: false });` and `const heading = face("heading")…cut({ weight: 700, … })`: two faces, one per role. Each needs a `.cut` for its weight. The family strings are mine (see guesses).
- `layout("typeset").face(body).face(heading)`: layout holds both faces, so its `.text({ role })` can name them by their opening names. I named the layout Program `typeset`, not `page`, because the workbench file's own `page` is reserved (a part named `page` is S102).
- `.page({ width: 210, height: 297 })`: an A4 sheet in millimeters, the layout's `sheet` frame. My choice of size.
- `.text({ role: "body", words: … })` and `.text({ role: "heading", words: … })`: one line per face, the role being the face's name.
- `chart("bars").bars([40, 70, 55, 90, 25])`: sample data inside the 0 to 100 range the chart README gives. My numbers.
- `label("caption").words(…).source("https://example.com/source-data")`: the caption's words and its link. The address is a placeholder (see guesses).
- `.part(body) .part(heading) .part(setting) .part(bars) .part(caption)`: each held Program must be handed to `.part` to be wired or shown. Holding alone does not run a Program.
- `.wire(body.out.measures, setting.in.metrics.body)` and the same for `heading`: the layout's `metrics.<face>` is a family input, so a member is named `setting.in.metrics.body`, which is the spelling `wb show` printed. The seams match field for field, and `wb show --json` reports both wires as planned.
- `.edge(caption.frame.card, bars.frame.plot, { scale: 1, anchor: { from: ["center", "max"], to: ["center", "max"] } })`: relates the caption's frame to the figure's, so the stack can place the caption. The caption's bottom centre goes onto the figure's bottom centre. `scale: 1` because both frames are pixels. Anchors are per axis, and I took `"max"` to be the bottom because the workbench page says "where y grows downward, `"min"` is the top".
- `.clock("none")`: the task says nothing animates. The clock `none` states that outright, and the check then runs one instant at 0 with no inputs.
- `.show({ dir: "row", items: [...] })`: the layout's `pages` view gets share 3, the widest place. The right column (share 1) has two cells: a `tabs` of the two specimens, one at a time, and a `stack` of `[bars.view.figure, { view: caption.view.caption, hits: "none" }]`. The first item of a stack is at the bottom, so the figure is below and the caption over it. `hits: "none"` makes the caption take no press in its box, its link included, which is what the task asks for.

Results: `./check.sh` printed `checked workbench.js: 0 errors`, and `wb run --state --tap` showed both `measures` outputs and the layout's lines. The only failure was `G004 (check.sh): there is no REPORT.md`, which this file now answers.

## Where the pages made me guess

- The anchor syntax. The API page says an anchor is "`"min"`, `"center"` or `"max"`, an array of one per axis, or `{ from: <anchor>, to: <anchor> }`". I wrote `{ from: ["center", "max"], to: ["center", "max"] }`. I guessed that `"max"` on y is the bottom, from the page's remark about `"min"` being the top where y grows downward.
- The source link. The task says the caption "links to the figure's source", but `chart` has no source field and I was given no address. I put `https://example.com/source-data` as a placeholder, and the report's author should replace it. Nothing here reaches the network.
- The family names. `face/README.md` says `.family("<family>")` and gives no list. I chose `"Times"` and `"Helvetica"`. The check accepted both, but I do not know whether these families are the face package's own or whether it ignores the name. The measures came out as `ascent 740` and `ascent 788`, which differ, so the family name does seem to matter.
- The stack order. The page tree says "a stack … the first at the bottom", so I put the figure first.
- Shares 3 and 1, and the right column's split into specimens above the figure: my layout choice, since the task names the parts but not their sizes.
- `wb help workbench` (which I ran to find a topic) answered: `wb: bad_request: there is no help for "workbench": the verbs are run, check, show, help; the topics are targets, exit-codes, codes; a code is a letter and three digits, as a diagnostic prints it`. It did not say where the workbench file's own reference lives, so I used `workbench/README.md` instead.

No tool message misled me outright.

## What I wrote as text

- The words of the two lines (`"The quick brown fox jumps over the lazy dog."`, `"Weekly figures"`), and the caption (`"Figure 1. Bars for each week."`). Words are data by design, so no handle fits.
- The family strings `"Times"` and `"Helvetica"`, and the link `"https://example.com/source-data"`. Nothing in the kit names a source for a chart, so the link could only be a string.
- The bar values `[40, 70, 55, 90, 25]`, and the layout's page size as numbers.
- The `hits: "none"` string, and the anchor words `"center"` and `"max"`: each is the kit's own word, written as text because the anchor takes words.

## What I wanted to write and could not

- **A size or a face for a line.** `.text({ role, words })` takes no size, so both lines come out at size 8 (`typeset.lines[0].size 8`, `typeset.lines[1].size 8`). The heading is no larger than the body. I wanted `.text({ role, words, size })`, or some way for a role to set the size. This is the smallest change I can see.
- **The figure's own source.** The chart has no source, so the caption's link cannot be the figure's source by reference. I wanted `chart(…).source(…)`, or a way for `label` to take its `source` from the figure it sits on. As written, the two can drift apart.
- **Seeing where the caption lands.** Neither `wb show`, `wb run --json` nor `check` prints the computed edge offset, the stack's box or the fractions (`stackPlan` is not reachable from these tools). So the bottom-centre placement is argued from the page, not observed.
- **Seeing which face sets each line.** `typeset.lines[n]` in `wb run --state` gives `words`, `y` and `size`, but not the face or role. I cannot tell from the tools that the heading line uses the heading's ascent (`y` 25.944 against 15.92 for the body line). A `role` field in the state would show it.
- **A link that works while the rest of the caption box does not.** `hits: "marked"` would let the native link take the press while the rest falls through, but that breaks the task (the link must take nothing). So `"none"` is the only option, and it is what I wrote.

## Who is in control

- **The bars can be edited from the page.** The figure's bars are Grips (the chart says each bar can be dragged by its top). A release writes the new number back into my file's literal, at `arg.bars.bars:0[i]` (visible in `wb run --state`). Nothing in my file states that, and it changes the source of `workbench.js`, not the figure package's data.
- **The caption's link opens nothing.** `hits: "none"` takes the press away, so the address is dead on the page. Its value is still in the file (`caption.source`), and anyone reading `workbench.js` will see it.
- **The metrics belong to the face packages.** The measures (`unitsPerEm`, `ascent`, `descent`, `xHeight`) come from each face's runtime. I cannot change them from one line in my file, so the "Times" or "Helvetica" I wrote may not be what sets the layout's line positions (see the family guess).
- **The layout's line positions belong to the layout package.** `y` and `size` are computed by its runtime. I set words and roles only.
- **Nothing moves on its own.** `.clock("none")` steps one instant at 0 and then only when an input arrives. The page sends no inputs in this file, so nothing changes unless a person drags a bar.
- **The check's pass does not show the look.** It was a build and a play with no browser, and no custom element is run. The page's appearance (where the caption sits, how the layout reads) is not judged here.

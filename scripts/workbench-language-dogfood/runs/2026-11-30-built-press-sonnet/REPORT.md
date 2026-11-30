# Report: the press

## Difficulty

2: the workbench pages and the package READMEs cover every line needed, and the file passed the kit's checks on the first run; the only care needed was in naming the faces and in not being able to see the page.

## What I wrote and why

- `.face(body)`, `.face(heading)`: the layout holds the faces, which is what gives it the input members `metrics.body` and `metrics.heading`. Holding runs nothing, so both faces are also `.part`s.
- `.part(...)` five times: each Program steps and can show a view.
- `.wire(body.out.measures, pages.in.metrics.body)` and the same for `heading`: the only way the measurements reach the layout. Two explicit wires, as `.wireEach` is for `to` families, not an input family. The fields match, so no `rename` or `set`.
- `.edge(caption.frame.card, figure.frame.plot, { scale: 1, anchor: ["center", "max"] })`: puts the card's bottom center on the plot's bottom center at one pixel per pixel. I chose an anchor over `offset: [40, 168]` because it says what is meant and follows a change of extent. `"fit"` would center it vertically, and `"stretch"` would cover the whole figure.
- `.clock("none")`: nothing animates.
- `.show({ dir: "row", ... })` with `share: 2` for `pages.view.pages` and `share: 1` for a column: the pages get the widest place.
- `{ tabs: [body.view.specimen, heading.view.specimen] }`: one specimen at a time. I named the views, not the bare parts, to say exactly what is shown.
- `{ stack: [figure.view.figure, { view: caption.view.caption, hits: "none" }] }`: the figure is first, so it is at the bottom and its frame is the box. `hits: "none"` is needed because the default, `"marked"`, would let the caption's `a href` take presses.
- No `page` import and no page wires: no package has a Control.

**A consequence of the task's item 4:** with `hits: "none"` the caption "links to the figure's source" but a pointer cannot follow the link. The link is in the drawing, as item 4 asks, and takes no press, as it also asks. I did not check whether the keyboard reaches it.

## Where the pages made me guess

- layout/README.md: "`.text({ role: "<a face's name in this file>", ...`" and "one per face the Program declares". "Name in this file" could be the JavaScript `const`, the opening name or the family. I took the opening name and made it equal to the `const`. API.md ("A Program that declares `<name1>` there has `<part>.out.<port1>.<name1>`") does not say plainly that a `program("<ns>")` argument declares the held Program's opening name. `wb show` confirmed the port names. To confirm the role, I read `layout/layout.runtime.js`.
- workbench/README.md: "`<anchor>` is `"min"`, `"center"` or `"max"`, an array of one per axis". I took `["center", "max"]` to apply to the same point of both frames. `wb show` lists wires but no edge or placement, and `check` prints none, so I could not confirm where the caption lands. I worked out offset (40, 168) by hand from the docs.
- workbench/README.md, tabs: "one cell at a time". Nothing I read says what each tab is labelled or which is first. Both specimens have the label "Specimen", so the two tabs may look identical. I did not see the page.
- The content (family names, cuts, A5 page, words, bar values, `https://example.com/press-figures`) is my own placeholder.
- No tool message misled me. `check.sh`'s only complaint on the first run was G004, the report not yet written.

## What I wrote as text

- `.text({ role: "heading", ... })` and `role: "body"`: `role` takes a string, so there is no handle to give (R4). It is not checked: I changed `"body"` to `"bodi"` in a temporary copy and `wb run` reported 0 errors. The line was silently set with the runtime's built-in square fallback metrics (its baseline moved from 25.848 to 26.136). The smallest fix is for `layout` to check `role` against its `face` names, or take a `ref("face")`.
- Otherwise only content: names, words, family names and the web address.

## What I wanted to write and could not

- A caption that lets presses through but can still be followed. `hits` is all, marked or none for the whole view, and item 4 wants none here.
- Tab labels ("Body", "Heading"): the tree has no key for them that I found.
- Text size, margins or position in the layout: it has no slot for them.
- Observed in the given packages, which I did not change:
  - `layout/pages.js` draws every line at `font-size="14"` and in no face, while the runtime sets lines at size 8.
  - Nothing wraps lines. I shortened the body line from a 58-character sentence for fear it would run off the 148 mm page.
  - The specimen uses `serif` whatever the family.
  - So the pages will not look as though they are set in the two faces; only the baselines depend on them.

## Who is in control

Happens with no line here stating it:

- The faces compute their measurements while running. At the single instant they reach the layout, which then sets its lines (confirmed with `--state`).
- The layout sets every line at size 8, starting at y 10, with a 2 mm gap, in the order of the `.text` calls. A role that matches no face gets fallback metrics.
- The caption's place and the figure box's shape come from the packages' frame extents (240×32 and 320×200).
- The caption covers the bottom 32 px of the figure, including the lower part of every bar. A bar of 16 or less has its top, which is its drag handle, under the caption; `hits: "none"` keeps it reachable.
- Dragging a bar rewrites the number in `.bars([...])` in this file (the Grip's target is `arg.figure.bars:0[i]`).
- Which specimen tab is open first, the tab labels and the column's split behavior on screen are the page's.

Cannot be changed by editing one line of this file: the text size, margins and spacing of the layout; the caption's size and type; the figure's size; how a specimen and a page are drawn. Renaming a face takes several lines: its opening name, its wire's member and its `role`. Swapping the two wires' sources would be accepted, since both faces send the same seam.

I read the given packages' source files in my folder. I did not open the kit's source, `log.jsonl`, `transcript.jsonl` or `stderr.txt`.

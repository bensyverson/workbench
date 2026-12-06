# Report of leg peg-sonnet (task peg)

Saved by the main thread from the leg's final message, 2026-12-06 (session 57). The main thread's check.sh run on this folder: exit 0, `RESULT views=4 panels=1 extents=0 controls=2 findings=0`.

File: `peg.bench`. Read only the listed files; the first Read of LANGUAGE.md and MODULES.md was truncated by the tool's size cap, so LANGUAGE.md was not read past line 379 nor MODULES.md past line 371.

## 1. Runs

3 check.sh runs.
- Run 1: 1 checker finding (A012), 0 script findings (views not run). Added the `n:` label.
- Run 2: 0 checker findings, 5 script findings ("sourceBox returned next to nothing (1 node)" on every state). Wrapped the textarea in a `.label` with text.
- Run 3: 0 and 0, "all passed".

## 2. Misleading diagnostics

None sent me the wrong way.
- A012 `The case 'px' takes the field 'n' with its label. tip: Write 'n: <value>'.` was right and the tip exact. It contradicts [arg.one-field] ("a one-field case takes no label") at first glance: that rule is about builder steps, and the kit's `Size.px` is a constructed case. VIEWS.md's panel snippet writes `.px(<n>)` unlabeled, and [panel.sizes] says `.px(<n>)`. The `view` package needs the label, so the spec's examples are wrong.
- The script's "returned next to nothing (1 node)" does not say what is expected (a minimum node count?). I guessed that a lone textarea was too thin and added a label wrapper. The message should state the threshold.

## 3. Fixes I wished the checker had offered

None beyond A012's own tip.

## 4. Guesses (in the file)

- After `if root == none { return … }`, `root` (a `Tree?` copied from `st.tree` into a `let`) narrows to `Tree` ([absent.narrowing]). The checker accepted it.
- `el(.textarea, .(on: play(edit), …), [])` shows the Control's last record by itself, with no `value` attribute. [gesture.play] says the control "shows the Control's last record's `value`", which settles it, but the checker cannot test it.

## 5. Strains

One: `send(select, Select(id: t.id.clamped()))`. `Select.id` is `int in 0...999`, so a tree id needs `.clamped()`, though a node's id is always in range; I wanted to write `t.id`. The stand-in `send` does not hold the record to the Control's type, so I cannot say whether `.clamped()` is required or only tolerated.

## 6. What I reached for first

- JSX/HTML-style nesting: `el(.ul, .(), [treeNode(...)])` for the tree, `.li` and `.ul` directly.
- `Control().text(max: 4096, lines: 4)` and `.record()` for the stand-in builder. Both accepted (`.record()` with parentheses although the case has no fields).
- Nearly wrote `if let` / `match st.tree { .some … }` for the optional tree; used the `== none` early return from [absent.narrowing] instead.
- Nearly wrote `value: st.source` on the textarea (HTML habit); dropped it per [gesture.play].
- Wrote `.noPaint` as a `background` for an unselected row. It is a Color member, but VIEWS.md defines `.noPaint` for SVG fill; its use as a CSS background is a guess, and `.rgb(…a: 0)` may be what is meant.

## 7. Nodes and attributes

`el(tag, .(attrs), [kids])` was pleasant. The closed `Tag` and `Attrs` refused nothing I wrote. A recursive view is a plain recursive function returning `Node` (`treeNode` maps `t.kids` through itself); it worked to depth 20 on the nested source. Keys use interpolation (`"head-{t.id}"`). `text()` is easy. `weight:` and `background:` take typed values, which is good.

## 8. Frames and units

Not used. The `text` frame is unused, no view is framed (the task allows it), and there is no extent function.

## 9. Gestures, Controls and targets

- `edit` is `pub let edit = Control().text(max: 4096, lines: 4).label("Source")`, played by `on: play(edit)` on the textarea.
- `select` is `Control().record().label(...)`; each tree node's head `div` carries `on: send(select, Select(id: …))`.
- Neither is declared in a `ui` block (stand-ins); the names match the package's step ports.
- No targets or Grips needed. `Select` is checked only as an argument, not against the Control, so I cannot say whether a mismatched record would be refused.

## 10. Panels

One, `rules` returning `Box`: a `col` holding `heading("Rules", …)` and `table([("Rule", .fill(weight: 1.0)), ("Calls", .px(n: 80.0))], rows, "The grammar has no rules.")`, each row `[label(r.rule, .()), label("{r.calls}", .(textAlign: .right))]`. A table fits: a short two-column list the kit should be able to say overflows or clips, needing no drawing. The tree and the source box are views because they are nested markup and a native text box.

## 11. Total views

- The empty source has no tree (`st.tree == none`), so `tree` returns a sentence.
- The error mark is `none`-safe: `src.slice(a, b)` is clamped by the language, so an error at 0 or past the end gives an empty string, and the mark then shows "(end of text)" instead of an empty highlight.
- No `[i]` index or `.get()` needed.
- Tested by the script's states: sum, nested, broken, blank, sum-node2. Unprobed: a failure past the end of the text (no state for it).

## 12. What I would change

- VIEWS.md [panel.sizes] and the panel snippets: write `.px(n: <n>)`, or make `Size.px` one-field-unlabeled so [arg.one-field] holds.
- State the minimum node count the script wants, or drop that finding; a single-node view is legal.
- Say whether a `Color` may be `.noPaint` for HTML `background`.
- Say in [gesture.send] whether `.clamped()` on an in-range int into a ranged record field is needed or only tolerated.
- MODULES.md, LANGUAGE.md: nothing.

## 13. Difficulty

2 (the spec and stand-ins matched; the only real snag was the labeled `px`). peg.bench is 87 lines; 2 GUESS lines (45, 53) and 1 STRAIN line (24).

## 14. VIEWS.md, rule by rule

- ui.view, ui.label (`///` label then note lines on each view; no complaint), ui.functions, ui.names: clear.
- render.receives, render.total, render.decides-nothing (the click is a Control record): clear.
- node.surface, node.el, node.text, node.tags, node.key: clear.
- attr.typed, attr.color, attr.table, attr.misplaced: clear. attr.input: unsure (`.textarea` has no `kind`; `rows`, `cols`, `placeholder` are on the table's textarea row).
- paper.light: unsure; chose `.ink(of: .shade)` for the chosen row and `.ink(of: .paper)` for text on a `.bad` span, assuming the inks work on a light paper.
- land.*, path.*: not used.
- gesture.one, gesture.play: clear. gesture.send: clear but see the strain. gesture.typed, set, bind, range, options, delivered, release: not used.
- grip.*: not used.
- control.decl: clear for the stand-in only. control.record: unsure how `Control().record()` relates to the `Select` input type. control.kinds: clear for `.text`, `.record`. control.keys, devices, generated: not used.
- panel.box, panel.props, panel.sizes, panel.pieces, panel.sends (none needed), panel.page: clear.

Predicted render check and path findings: none for tree (weight and background on `div` are "any"/HTML per the table), sourceBox (the `label` wrapper is valid; `rows`/`cols`/`placeholder` on `textarea`), errorMark (`.pre` with `span`; `background: .ink(...)` on a span is HTML-legal) and the rules panel (G003, G005 do not apply). Paths and H011: none (no targets). W009: none (the text Control's `max` is 4096 against `Edit` with no range). W012: none (no drag). The `.noPaint` background is the one unsure place: W007 or a color finding if the render check refuses it.

# Report of leg peg-haiku

Saved by the main thread from the leg's final message, 2026-12-06 (session 57).

Leg peg-haiku (task peg) report. Only peg.bench was written, in /Users/ben/git/workbench/scripts/bench-view-dogfood/legs/peg-haiku/peg.bench (66 lines). Read scope: the brief's listed files, plus the rest of LANGUAGE.md and MODULES.md (both truncated at the first read) and the two packages in my folder. I did not read project/agents/subagent.md or any other repo file. Where VIEWS.md leaned on files outside my list (kit/API.md, kit/view's press.js, kit/page's hold, the native design) I did not open them.

**Runs:** 3 check-script runs.
1. 2 checker findings (A056 on `Select(id: t.id)`, since `id` is `int in 0...999`; A012 on `.px(64.0)`, which needed `n:`). Script did not run the views. Fixed both: `.clamped()` on the id, `.px(n: 64.0)`.
2. 0 checker findings, 4 script findings: "error on <state>: returned next to nothing (1 node)" on the four parsed states. I had returned an empty div for a parsed source. Changed the view to show the source again in every case, with the mark and message only on failure. My reading of VIEWS.md's "the source again ... A source that parsed shows no mark and no message" is that the source still shows.
3. 0 checker findings, 0 script findings: "all passed". I did not confirm the exit status separately: the pipe through grep hid it.

**Misleading diagnostics:** none wrong. A056's tip (`.clamped()`) was right. A012's wording "takes the field `n` with its label" was clear.

**Fixes wished:** the checker did not offer a fix for a plain `int` into an `int in` field beyond the two tips it gave. Nothing else to add.

**Guesses (GUESS lines, 2):**
- `source`: a textarea's child text is the value shown before any edit. Not settled by the pages; the check script's run did not reject it.
- `error`: a failure past the end is marked with the words "end of text", as there is no character to mark. VIEWS.md has nothing on it.

**Strains (STRAIN, 1):** `source`. `play(edit)` shows the Control's last record, which starts empty, yet the box must show `st.source` now. I wanted to bind the text to the state; VIEWS.md gives only `play` for a native control. The child-text workaround is the GUESS above.

**What I reached for first:** `<tag>` names and attributes were all in the table. From HTML I nearly wrote `<pre>` for the source. Pre is not in `Tag`; I used `code`. From SVG/CSS I wanted a `class` on the error span for styling. VIEWS.md's `class` is a String, which I did not use. Nothing failed.

**Nodes and attributes:** `el`, `text`, `Attrs` were straightforward. The recursive `node` (a list item per tree node, its children as a `ul` built by `map` over `kids`) worked to depth 20 in the nested fixture. `key:` on each `li` was simple. A chosen node is marked with `background` set from a typed `Color?` local: `let mark: Color? = if ... { Color.ink(of: .accent) } else { none }`. The qualified `Color.ink(of:)` was needed where a `.ink` shorthand would not infer through the optional.

**Frames and units:** not applicable. peg is a text view, no `frame`, no `at`, no `Node @ <F>`.

**Gestures, Controls, targets:** `send(select, Select(id: ...))` on each `li`, `play(edit)` on the textarea. `edit` is `Control().text(max: 4000).label("Source")` (the `Edit` record is `{ value: String }`, which fits a text Control). `select` is `Control().record().label("Chosen node")`, because a view only sends it. The fixture's `select` input is `[Select last 1]`, and the Control's name is its `let`'s, so the names match. No path or target is written; the page has no `set`/`bind` for this package.

**Panels:** rules are a `table(...)` from the view package's pieces, `(String, Size)` columns with a `.fill` and a `.px(n:)`, rows as `[[Box]]` from `label(...)`. The table went through with no finding. I used the panel because the table is a Box and needs no pixel width from the browser.

**Total views:** no index is read raw. Indexes into the source go through `slice` (held to 0...count); the mark is conditional on `errorAt < count`; the tree is narrowed by `st.tree == none` before use. Empty, first-character failure and past-end failure all return nodes with no trap, and the fixture confirmed it (no W001 in any run). Only `slice` and `get`-style reads are used.

**What I would change, most important first:**
1. VIEWS.md: say how a native textarea shows a state value that is not a Control's record, or add a `value:` bind that reads a `Path`/state. `play` alone cannot show the current source on load.
2. VIEWS.md: say whether a parsed source is shown again in the view or left blank. The spec reads both ways.
3. VIEWS.md: `Tag` has no `pre`; a monospace block is not spelled anywhere. Either add `pre` or give `code` as the spelling.
4. The checker: for an `int` into an `int in` field it gives `.clamped()` and a conversion alias. Good. It could also say which literal value the range needs.
5. `langplay` (fixture): `State.tree` is an optional `Tree?`, so the empty-source branch is needed in every tree view. Fine, but worth a doc line.

**Difficulty:** 3 of 5 (the checker was clear; the hard part was deciding what the empty and parsed states show from the spec's sentence).

**Counts:** peg.bench 66 lines; 2 GUESS lines, 1 STRAIN line.

**VIEWS.md rule by rule** (one line each; for misled/missing/unsure, the note):
- [ui.block]: unsure. Stand-in used (top-level pub fn / pub let), as "What does not check yet" says. The block itself was not written.
- [ui.view]: clear.
- [ui.panel]: clear.
- [ui.label]: unsure. Labels went through the `label(...)` builder step (`.label("Source")`), per the stand-in note; the doc comment label rule does not apply to a top-level stand-in.
- [ui.names]: unsure. `edit` and `select` are top-level `pub let` Controls, per the stand-in; `[ui.names]`'s "a name the block does not declare is refused" has no effect yet.
- [ui.functions]: clear. The recursive `node` is pure.
- [render.receives]: clear. View receives (st, p, v); I used only st and the Program's name, not `v`.
- [render.total]: clear. Every index path is safe by slice or by a narrowed optional.
- [render.decides-nothing]: clear. Selection is a Control record that `step` keeps (`selected`).
- [node.surface]: clear.
- [node.el]: clear.
- [node.text]: clear.
- [node.tags]: clear. All tags used are in the table. `pre` was not, so I used `code`.
- [node.key]: clear. `key` on each `li`.
- [attr.typed]: clear.
- [attr.table]: clear. Used `background`, `color`, `weight`, `rows`, `placeholder`, `key`, `on`.
- [attr.misplaced]: unsure. `rows` and `placeholder` on textarea, `background` on li/span and `weight` on span are in the table; I expect no W007.
- [attr.color]: clear.
- [attr.input]: clear for `.textarea` with `on: play`.
- [land.*]: missing. Not used; no framed view in peg.
- [path.*]: missing. No target in peg (no set/bind).
- [gesture.typed]: clear.
- [gesture.one]: clear. One `on:` per element: li has `on: send`, the textarea has `on: play`.
- [gesture.send]: clear. `send(select, Select(id: t.id.clamped()))`.
- [gesture.play]: unsure. The textarea shows the Control's last record, not the state, so the initial source depends on it (see the STRAIN).
- [gesture.range]: clear. Not used on a range; `Select` id clamped.
- [panel.box], [panel.props], [panel.sizes]: clear.
- [panel.sends]: clear (none used).
- [panel.pieces]: clear. `table`, `label`.
- [control.decl], [control.kinds]: clear. `text` and `record` kinds.
- [control.refused]: unsure. `Select(id: t.id.clamped())` avoids N012, but `Select` values also come from `t.id` which is always small; not checked by me.
- [render.check]: clear, as expected.

**What I expect the render check and the paths to say about peg.bench** (predicted; the render check is not built):
- Every `el` attribute is on a tag its row names. I expect none of W007 or G002 (no finding).
- `key` on `li` siblings is unique (t.id); I expect no G008.
- The `li` click (send) and the textarea play each have one `on:`. I expect no W005/N013.
- The `Select(id:)` ranged field: the `.clamped()` covers it; I expect no W009 or N012.
- The `Color?` local set to `none` for non-chosen nodes: I expect no finding (background absent).
- No path is written (no set/bind on a target). I expect H011 and H012 to be `none`.
- Where I am unsure: the textarea child text vs. the play value (no finding predicted, but the render check may flag the child text as conflicting with the play value); and `code` used for monospace.
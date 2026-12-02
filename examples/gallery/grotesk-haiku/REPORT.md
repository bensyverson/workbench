# REPORT

## 1. What I built

A small Grotesk-style workbench. The face is one Program in `workbench.js`: a `proportions` call (stem width, x-height, cap height, roundness, all literals) and six glyphs (H, I, l, n, O, o), each a few builder calls (`metrics`, `stem`, `bar`, `ring`, `arch`) with literal arguments. The package `grotesk/` holds the language and the outlines:

- **1. The language**: `grotesk/grotesk.dialect.js` (state, the `word` Event input, the `em` frame) and `grotesk/grotesk.grammar.js` (the `typeface` builder: root `proportions`, child `glyph` with its components). The Program is `workbench.js`.
- **2. The letters, drawn**: outlines are computed in `grotesk/grotesk.runtime.js` from the record's calls and proportions (rounded rectangles with cubic corners, arches, rings with reversed counters; no path data is typed in). `grotesk/view.js` draws them as SVG `path` elements and draws the handles.
- **3. A word**: the text Control `word` in `grotesk/grotesk.ui.js` plays the Event input `word`; the runtime sets each glyph at its advance (`state.line`).
- **4. Handles**: two Grips in `grotesk/grotesk.ui.js`. `stemWidth` (length grip, beside the left stem of H) writes `arg.Grotesk.proportions:0.stemWidth`; `xHeight` (length grip on the rail left of the word) writes `arg.Grotesk.proportions:0.xHeight`.
- **5. The font, saved**: the action `saveGlyphs` in `grotesk/grotesk.ui.js`, implemented in `grotesk/save.js`; it returns the whole face as an OpenStep plist in the Glyphs format (formatVersion 2, one master, `paths` with `closed = 1` and `"x y LINE|CURVE|OFFCURVE"` nodes).
- **6. A check**: a table tile `metrics` in `grotesk/grotesk.ui.js` over the glyph list (name, advance, nodes, contours).

Not built, as the task says: variable font, TTF, UFO, ink traps, a/g variants, double-click editing. Interpolation check not built (the metrics table is the check).

## 2. Where the documents misled me

- **`docs/kit/define/README.md` ▸ "Argument overrides and sites"**: the address form `arg.<tag>.<slot>…` is described with `<tag>` as the call's Ref id but no example for the root construct. The tag of the root is the Program's opening name (`Grotesk`), and I only found that by trial (`arg.face…` and `arg.root…` were refused as H011). `docs/kit/API.md` should say so.
- **`docs/kit/define/README.md` ▸ `defineUI`, Grips**: "`at`, `axis` and `center` give a point" is not clear enough that `axis` is a lambda returning a direction vector. The first try (`axis: "x"`) failed with U018, which says "axis is 'x', not a lambda", so the fix was learned from the error.
- **`docs/kit/define/README.md` ▸ `defineUI`, Grips**: the grip kinds (`translate`, `length`, `rotate`, `scale`) are listed but none of them says what value the drag writes (what `length` measures, from `center` or from `at`, and in what sign). I worked it out by trial with the kit's check.
- **`docs/kit/API.md` ▸ `defineUI`, Controls and views ("its range is the target's own (… or the param's)")**: this implies a Grip can target a param. The check (G121) refuses a Grip whose `to` is `param.<name>` and asks for an argument literal. The task asks for arguments, so I used `proportions` args; the docs and the check disagree.
- **`docs/kit/API.md` ▸ "The record" and `defineGrammar` example**: the example shows a child's list entries as `{ name: "<name2>", … }`. With `opens: [name("glyph")]` the key is the namespace (`{ glyph: "H", calls: [...] }`), not `name`. My first runtime read `g.name` and failed with N002.
- **`docs/kit/API.md` ▸ "Checking and showing"**: says `wb show <target>` "lists the addresses". It printed parts, params and views but no argument addresses, and `wb show --state` is not a flag (`--state` is on `wb run`).
- **`docs/kit/API.md` ▸ `defineUI`, actions**: `actions` are "trusted functions the host runs", and the `gives` contract (`{ name, type, bytes }`) is only in `docs/kit/page/README.md` ▸ Actions, not next to the key. I found it there after the first action failed (H013).

## 3. What I had to guess

- **Stem width lives in one `proportions` call, not as a `param`**: the check requires Grips to bind to call arguments, and the name must contain `stem`. Every glyph reads it from the record, so one literal moves all six.
- **Roundness** is a corner radius as a share of half the box (0 = square corners, 1 = full ellipse), with the cubic handle constant 0.5523. It is not a squircle exponent.
- **Frame direction**: the frame's y points down, so every glyph point is drawn at `(x, -y)` and the grips are in the same frame coordinates. The `em` extent is fixed: x from -100 to 2400, y from -900 to 300.
- **Geometry**: stems are `inset` from the left or right edge, with the right stem's position tracking the stem width; the bar's ends, the arch's shoulder (0.6 of x-height) and the ring's overshoot (12 units, a literal in each `ring` call) are my choices. An arch is one closed contour with two legs, so `n` is a single shape. Overlaps (stems over bars) are not merged; contours overlap.
- **Glyphs file**: `formatVersion = 2`, so the layer's outline key is `paths` (I used `shapes` first and the check found no paths); names are quoted; `ascender 800`, `descender -200`, `unitsPerEm 1000` are my choices; node coordinates are rounded to 0.1.
- **Grip kinds**: `length` for both grips. The stem grip measures from the stem's left edge along x; the x-height grip measures from the baseline along y. `axis` is `[1, 0]` or `[0, 1]`.
- **Clock**: `demand: true`; the runtime recomputes the whole state from the record and the word each step, so nothing is kept between steps.
- **Default word**: `Hon` in both the Control's `value` and the runtime's initial state.
- **Scope of the word**: a word is sent by the text Control; the runtime takes the last record in the step.

## 4. Kit gaps

- **Actions cannot be run from the page.** The `saveGlyphs` action is declared and works under the check (6 glyphs exported), but no button, menu or view offers it to a person, so the font cannot be saved from the page. Needed: a button for a `gives: "file"` action in the Run panel that downloads the bytes. Smallest change: a page control that calls `runAction` for each declared action with `gives: "file"`.
- **A typed word is lost on a Grip write-back.** A drag writes the number into the text, the part rebuilds, and `init` runs again, so the Event input's last word is reset to the default. The text Control does not write its value back to the text either. Needed: the part's state, or at least a Control's last record, survives a rebuild that does not change the Dialect's state shape. Smallest change: a rebuild keeps the run's state (or the last record of each Event input) when the record's shape is the same, and only reruns `init` for a new text.
- **Argument addresses are not listed.** A Grip's `to` must name an argument address, and the address's tag for the root is not shown anywhere I could read. Needed: `wb show` should print each call's argument address (`arg.<tag>.<slot>…`) beside the call. Smallest change: one row per argument address in `wb show`.

## 5. Difficulty

**4 / 5.** The hardest part was the write-back contract: a Grip must bind to a literal in a call, so I had to restructure the face around one `proportions` call and find the root's address tag by trial, while the outline math (corners, arches, reversed counters) and the `.glyphs` plist are ordinary work by comparison.

# REPORT

## What I built

A language for a Grotesk-style face, `grotesk`. A Program names a face (`face("Name")`) and gives its proportions as literals: `stemWidth`, `contrast`, `roundness`, `xHeight`, `capHeight`, `ascender`, `descender`. Each glyph is a child (`.glyph("n")`) built from components: `advance`, `stem(x, bottom, top)`, `barUp`/`barDown(left, right, y)`, `bowl(left, right, bottom, top)` (a ring with a counter) and `arch(left, right, top, spring)` (a shoulder joined to a leg). There are seven glyphs: l H E T o n d. Outlines are cubic Béziers computed from the arguments. `roundness` sets the handle length (circle to squircle), `stemWidth` sets the stems and the ring and arch walls, and `contrast` thins the horizontal strokes. Overlapping contours are left overlapping (no overlap removal).

Where the six parts live:
1. **Language**: `grotesk/grotesk.dialect.js`, `grotesk/grotesk.grammar.js`, and the Program in `workbench.js`.
2. **Letters drawn**: `grotesk/geometry.js` computes the outlines, `grotesk/grotesk.runtime.js` puts SVG path data in the state, and `grotesk/view.js` (a `render` view) draws it.
3. **A word**: the `word` text Control in `grotesk/grotesk.ui.js`, handled by the runtime, which advances the pen by each glyph's advance.
4. **Handles**: three Grips in `grotesk/grotesk.ui.js`, bound to `stemWidth` (beside a stem), `roundness` (on a bowl or arch curve) and `contrast` (on the inner edge of the top stroke). `view.js` draws them.
5. **Saved font**: the action `saveGlyphs` (`gives: "file"`), implemented in `grotesk/glyphs.js` as a Glyphs 2 style OpenStep plist, one master, closed paths, curves as two off-curve nodes then a curve node.
6. **Check on the font**: the `metrics` table tile in `grotesk/grotesk.ui.js` (advance, paths, nodes, curves, lines, left, right per glyph). I did not build the interpolation check.

`check.sh` last reported no violations except the missing REPORT.md, which this file fixes, and two kit gaps.

## Where the documents misled me

- `define/README.md` (Grips) says `at`, `axis` and `center` are lambdas and `to` is "a target string". Actually `to` must be a lambda too, and `axis` and `center` must be lambdas (U018 "not a lambda"). API.md's Grip example has `to: (<item>, s, $) => "<target>"`, which is right, so the two pages disagree.
- `define/README.md` lists `unit?` as a Grip key without saying it belongs only to `rotate` Grips (`"deg"` or `"rad"`). I learned that from U018.
- `<tag>` in `arg.<tag>.<slot>#<n>:<i>` is never defined. The only example is `s.op#1:1.ratio`. I guessed the tag is the root Program's name and that a `once` slot has no `#n`, so `arg.sans.stemWidth:0`. The page accepted it, but I was not told it would.
- API.md's `defineGrammar` snippet writes `opens: [name("<ns>")]`. Following that, a child's name lands in the record under the namespace key, not `name`. With `name("glyph")` my `record.glyph[i].name` was undefined, and I only found out when the run failed with N002. record.md describes this, but the snippet leads you to it.
- A Program name may not equal the workbench's name (B002). Neither workbench/README.md nor START.md says so.

## What I had to guess

- The maths of the Grip kinds (`length`, `scale`) is not documented. I assumed `length` = distance from `center` along `axis`, in frame units. For `scale` I assumed a ratio of distances from `center`, and set `center` so the handle sits where the current value would put it. I cannot tell whether the numbers written for roundness and contrast follow that rule. `check.sh` accepts them: each handle writes one number and the outlines follow.
- Frame direction: y runs down, so the runtime negates the font's y.
- The extent of the `page` frame is fixed (word at most 6 letters), because `extent(record)` cannot see the word.
- Handle fallbacks: if the typed word has no glyph a handle belongs to, the handle sits at a fixed spot left of the word.
- Missing glyphs are skipped with a 300-unit advance.
- The runtime recomputes every frame from the record, so edits and drags show without waiting for input. `clock: { frame: true }` was my choice.
- The default word "Hold" is written in both the UI Control and the runtime's `init`.
- The .glyphs layout is Glyphs 2 style, written from memory (`nodes = ("x y TYPE")`), since the task named the format but not its keys.

## Kit gaps

- **Face-level numbers cannot be shared with glyph calls.** `xHeight` and `capHeight` are literals in the face, and each glyph repeats the heights as its own literals (R5 forbids a `const`). A handle on `xHeight` would not move the glyphs. Smallest change: let a builder argument be a reference to a declared param or slot (`$.xHeight` is only for params, and this Grammar's params have a different form), or let a Grip write one number to several call sites.
- **A `length` Grip gives frame units only.** Unit-less proportions (roundness 0.2 to 0.9, contrast 0 to 0.6) cannot be dragged by distance. Smallest change: a documented `scale` factor for `length` Grips (a `factor`/`per` key), or documentation of what `scale` computes.
- **The action is never offered to a person** (KG01 from the check). Smallest change: a generated action button in the part's panel.
- **A typed word is lost when a Grip commit rebuilds the part** (KG02). The text Control cannot write its value back, and `init` runs again. Smallest change: carry state across a rebuild whose record did not change in shape, or let a Control declare `to` for a string argument.
- **No way to hide a Grip that has no anchor.** When the word lacks the glyph a handle belongs to, the handle sits at a fallback point. Smallest change: an optional `disabled` or `hidden` lambda on a Grip.
- **No interpolation check.** The task allows a table or a check. I built the table only, because a second setting of the face needs a second Program or a param, and a Program here has none.

## Difficulty

3: the language, runtime and view followed the pages, but Grip semantics and addresses were guessed, and several errors only showed when the parts ran.

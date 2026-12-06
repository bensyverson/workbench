# Report of leg lens-sonnet (task lens)

Saved by the main thread from the leg's final message, 2026-12-06 (session 57).

Leg lens-sonnet: wrote /Users/ben/git/workbench/scripts/bench-view-dogfood/legs/lens-sonnet/lens.bench (about 150 lines). check.sh printed "all passed" on the third run.

Caveat: the Read tool truncated LANGUAGE.md after line 379 of 504 and MODULES.md after line 371 of 479. I did not read the rest of either. VIEWS.md, rules.md, lens.md, the fixture and the view package were read in full.

## 1. Runs
3 check-script runs.
1. 15 checker findings, 0 script findings. I fixed the missing `Color` and `Size` imports and gave `ink` a type. The `Control().kind(...)` call was also wrong, so I changed it to `.record()`.
2. 1 checker finding, 0 script findings (A012, `.px(32.0)`). I switched to `.px(n: 32.0)`.
3. 0 checker findings, 0 script findings. All passed, with 3 views, 1 panel, 2 extents and 1 Control.

## 2. Misleading diagnostics
- **A063 `kind holds cases and is not a step itself.`** I wrote `Control().kind(.record)`, copying the stand-in builder's field name. The tip ("Call one of its cases") was right. But it conflicts with VIEWS.md, which says `Control().<kind>(...)`, and the builder's `kind` is a list field. The message is fine. The page should say "call the case by its name: `Control().record()`".
- **A034 `.accent needs a place that says its type.`** This fired on `let ink = if pick { .ink(of: .accent) } else { ... }`, and fired six times, at `.ink` and at `.accent` inside it. One error at the `let` would be clearer. The tip, "give the place a type", was right.
- **A012 `The case px takes the field n with its label.`** VIEWS.md `[arg.one-field]` says a one-field case takes no label. That rule governs builder steps only, and the `Size` union is not a builder step. MODULES.md's "Arguments" intro explains this, but I missed it. A tip pointing at `[settle.construct]` would have helped.

## 3. Fixes I wished the checker had offered
- A034 on a `let` initialized from an `if` of `.case(...)` values could offer "write `let ink: Color = ...`".
- A002 "There is no type Color" could offer "`Color` is exported by package `view`; add it to your `use` braces". Both missing imports (`Color`, `Size`) needed this.

## 4. Guesses
- **`.record` Control kind for the table row click.** The `.record` kind is described as "only a view sends it" and is listed beside drags. No kind is listed for "a click picks a row". The checker accepted it. Nothing says whether `.record` is right for a click with no drag.
- **Frame y direction.** I assumed +y points down on screen, because the extent's min is the top left. The task page says "y up from the axis". The spec should say which way a framed view's y runs.
- Cell-level `on: send(choose, ...)` on a `label` Box. Props has an `on`, so the checker took it.

## 5. Strains
- The Control is `Control().record().label("...")` instead of `control choose = .record`. This is the stand-in builder, as expected.
- **Radius Grip.** I wanted to drag the radius from its center of curvature, or by the curve's apex. `.length` only has a linear `axis`, and the value-per-unit is not linear on screen. I used `axis: vec2(1, 0)` at a handle placed half a semi-diameter up from the vertex. A radius drag therefore has an arbitrary feel. I would want something like an `.arcRadius` kind, or `to` plus a function.
- Handles are circles with an `on` and a fill. The spec says there is no Grip declaration. That fits, but I wanted a "handle" helper for the repeated `el(.circle, .(at:, r:, fill:, on: grip(...)), [])`.

## 6. What I reached for first
- `Control().kind(.record)`, from "builder step" habits. The checker gave A063.
- `.px(32.0)` unlabeled, from SwiftUI and CSS habits. The checker gave A012.
- `viewBox` and `width`/`height` on the svg. I did not write them, because `[land.root]` forbids them.
- `if let` and ternary `?:` for the "none" focal length. I used `if ... else` as an expression.
- Hover and selection CSS classes for the chosen row. I used `bold` and `background: .shade`.

## 7. Nodes and attributes
`el(.tag, .(attrs), [kids])` was easy to write, and the closed `Tag` and `Attrs` records caught nothing wrong because I used the table. Colors need `Color` imported, and an `if` of `.ink(of: ...)` values needs a typed `let`. Building the child list with `var kids: [Node]` and then `kids = kids + surfaceNodes(...)` worked. I had no recursion (no tree in the lens task). A `[Node]` helper per surface read well. `text(...)` as a child of `.text` worked, and `"{i + 1}"` interpolation inside it worked. I used no `key:`. The doublet's surface list is static, but a longer design would need one per surface (see the predictions).

## 8. Frames and units
- `sectionExtent` returns mm from the min x of -8 to the last vertex plus 12, and y from -(tallest semi + 8) to +(tallest semi + 8). `spotExtent` is the min and max of the hits plus a 0.5 mm margin, and at least [-1, 1] on both axes.
- The geometry (axis line, polyline profile) is in frame units, and strokes are in pixels (`strokeWidth`). Everything lifted with `at:` is drawn around 0, 0 in pixels: the handles with `r: 5`, the numbers with `dy: -6`, the spot dots with `r: 3`.
- **Guessed:** a polyline's points are frame points (they are `points`, a geometry row). I also guessed that `v.extent ?? sectionExtent(st, p)` is the right use of `v.extent`. `v.extent` is `none` for a view with no frame, and the stand-in cannot declare a frame, so I always have the fallback.
- The task asked for the `section` and `image` frames. The stand-in cannot write `-> Node @ section`, so the link between my views and those frames is not declared.

## 9. Gestures, Controls and targets
- Control: `choose`, kind `.record`, over the fixture's `[Choose last 1]` input.
- Grips: every handle is `.length(to: p.surface[i].<field>, axis: ...)`. There are 3 per surface, minus the gap handle on the last (4+... the doublet shows 11 grips).
  - Radius: `axis vec2(1, 0)`.
  - Semi-diameter: `axis vec2(0, 1)`.
  - Gap thickness: `axis vec2(1, 0), step: 0.1`, placed mid-gap on the axis.
- Targets are the paths `p.surface[i].radius`, `.semi` and `.t`. `i` is a computed index from `indexed()`, and `[path.literal]` says write-back needs a literal call. The fixture's Programs do give literals for each field, so I expect the writes to apply.
- Row click: `on: send(choose, Choose(row: i.clamped()))`. The `.clamped()` is needed because `i` is an `int` and `row` is `int in 0...15`.
- I could not say what happens at a 17th surface (the range is 0...15 and the list max is 16). `.clamped()` would hold row 15.

## 10. Panels
I wrote one, `prescription`, because the task suggested it and a table that must fit fits the kit-solved `Box`. Boxes used: `col`, `row`, a `heading`, two `field`s, and a `table` of `grid` rows of `label`s with `.px(n: 32.0)` and `.fill(weight: 1.0)` columns.

The cross-section and spots are `Node` views, since they are pictures. The table is a panel: columns, scrolling and header come free. The only strain is `label` as the clickable cell, because `button` seemed a worse fit for a whole-row click.

## 11. Total views
- Vertex: `st.vertex.get(i) ?? 0.0`. This traps nowhere, and a design with fewer vertices than surfaces falls back to 0.
- Extent: `st.vertex.get(st.vertex.count - 1) ?? 0.0`, and the extent is at least 12 mm wide. The tallest surface starts at 1.0.
- Spot extent starts at [-1, -1] to [1, 1], so it is never degenerate, even with no spots.
- No list indexing with `[]` in my views, except `p.surface[i].<field>` in a path, which is a target and not a read.
- Focal length 0 shows "none", and a flat surface shows "flat".
- Empty table: the `table` helper's `whenEmpty` says "no surfaces".

## 12. What I would change
1. VIEWS.md "What does not check yet" should say how `Control()` is chained: `Control().<kind>()` with the case called by name. It should also say the stand-in has no record type, so a `.record` Control can't say which input it plays.
2. VIEWS.md should state which way y runs in a framed view and what "up" means for a Grip's `axis`.
3. VIEWS.md should say whether a grip's handle position is the "value" point, or just where you draw it. I wanted a radius kind.
4. The `view` package should export a small handle helper, or the spec should show the standard handle shape.
5. `[arg.one-field]` should point out that it is for builder steps only, and that a plain record or case keeps its label (`.px(n: 32.0)`). I had it half-remembered from MODULES.md and was wrong in practice.
6. A diagnostic's tip for a missing type should list `use "view" { <Type> }` when the type exists in an imported package.

## 13. Difficulty and counts
Difficulty 2: the spec is detailed and the stand-ins are workable, and the only blocks were import and labeling slips.

Counts: lens.bench has about 150 lines, 4 GUESS lines and 3 STRAIN lines.

## 14. VIEWS.md rule by rule
- ui.view: clear
- ui.label: clear (`///` first line)
- ui.frame: clear (extent function), but the frame declaration is not written
- ui.names: unsure (the stand-in `Control` has no record type)
- ui.preview: missing (not used)
- ui.functions: clear
- ui.unlowered: clear
- render.receives: clear
- render.total: clear (used `get`)
- render.decides-nothing: clear (row choice is a Control's record, kept by `step`)
- node.el: clear
- node.text: clear
- node.tags: clear
- node.key: unsure (I did not give keys; the doublet's lists are static, but a changing list wants them. The task does not say whether the three handles per surface need keys.)
- node.reserved: clear
- attr.typed: clear
- attr.table: clear
- attr.misplaced: unsure (see predictions)
- attr.color: clear (`.ink(of: ...)` needs a type context)
- attr.input: not used
- paper.light: clear
- land.units: clear
- land.root: clear (one `.svg`, no viewBox or size)
- land.at: clear
- land.extent: clear
- land.mirror: not needed
- path.target: clear
- path.roots: clear
- path.each: clear (computed `i`)
- path.value: not used
- path.literal: unsure (the fixture is literal, a longer design may not be)
- gesture.typed: clear
- gesture.one: clear (one `on` per element)
- gesture.send: clear
- gesture.set, gesture.bind, gesture.play, gesture.range, gesture.options: not used
- gesture.delivered: clear
- gesture.release: clear
- grip.handle: clear
- grip.kinds: **misled** for a radius. I read `.length` and `axis` three times; "the frame vector one unit of the value moves the handle" does not fit a curved surface's radius. What I did: axis (1, 0) at a point up the surface. What would help: a worked example of a radius-like value, or a statement that it's a linear approximation.
- grip.clamp: clear
- grip.drag: clear
- grip.disabled: clear
- control.decl: unsure (the stand-in builder is what I wrote)
- control.record: unsure
- control.kinds: **misled**. I looked for a kind for "a click that sends a row" and found only `.record`, whose note says "only a view sends it (`[gesture.send]`, `[drag.record]`)". It sounded like a drag-only kind. I used it because `gesture.send` fits. What would help: say `.record` serves a view's click as well.
- control.keys, control.devices, control.refused, control.generated: not used
- drag.*: not used
- panel.box: clear
- panel.props: clear (the `on` prop on a `label` is allowed in the stand-in)
- panel.sizes: clear
- panel.sends: **misled**: I guessed a click on a `label` is as good as a button's, since `[panel.sends]` talks about a button's `on: send`. What would help: say which box kinds take `on` (G002's table is in kit/panel, which I can't read).
- panel.pieces: clear
- panel.page: clear
- render.check: clear

## Predictions
- **W007 / G002: on the label cells' `on:`.** I expect none or G002: if `label` takes no `on` in kit/panel's table, G002 on 20 cells. Honest odds: 50/50.
- **W007 on the `.text` in the cross-section.** I wrote it with `at:` and `dy`. I expect none. The axis `.line` and `.polyline` are geometry without `at`, and I expect none.
- **W007 on the spots' lines.** Lines in frame units with no `at`: I expect none.
- **W009 on the `.length` Grips.** No bound controls. None.
- **W012:** no `over`, no drag. None.
- **G008:** no `key:` on sibling elements in the cross-section. The check says only keys used twice are a finding, so none.
- **H011.** I expect none for the fixture (literal arguments), and every handle drawn disabled on a Program whose arguments are names. The paths I write are `p.surface[i].<field>`, a computed index into a list reached through a loop in my view, but the fixture's call is one literal per surface, so I expect none.
- **W001:** none. Totals checked with `get` and defaults.
- **G003:** none. No meter.
- **G005:** `table`'s `grid` has `scroll: true` and `height: .fill(...)`, so none.
- A render-check failure I might have missed: handle circles at `at: vec2(x0, ...)` where the Grip's `axis` y runs the wrong way (see guesses). That would be a feel finding, not a code.
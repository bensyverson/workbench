# Report: lens-sonnet (lens.bench)

Read: README, LANGUAGE, MODULES, VIEWS in full; rules.md, tasks/lens.md, fixture and shade code. Pages leaned on unread files: the bench-gpu plan, VIEW-CODES.md, the audio spike, the stage 4 design, backlog (all only cited).

1. **Runs:** 4.
   - Run 1: 0 KNOWN GAP, 4 REAL (A034 `pt` unknown; 3x A007 from `chart(...).x`); I wrote the lambda type in the let and a local for the chart color.
   - Run 2: 21 KNOWN GAP (all R002: `[Optic max 16]` value and loop over a list), 0 REAL; I checked pixels by hand in a scratch (since deleted).
   - Run 3: same, 21/0, a confirming re-run.
   - Run 4: same, 21/0, after adding GUESS/STRAIN/GAP markers.
   - `check.sh` passed ("all passed").
2. **Misleading diagnostics:**
   - `A034 The type of 'pt' is unknown here` (run 1) for `let shader = (pt) => {...}`. Its tip said write `(<a>: <T>) -> <R> =>`, which sent me toward `(pt: vec2f) -> vec4f =>`. The real fix was the `gpu (vec2f) -> vec4f` type on the let (MODULES `[gpu.word]`). The tip should say so when the lambda is bound for a surface.
   - `A007 Expected `vec2f`, found `f32`` (x3) at `chart(pt * K).x` in run 1. It named the wrong types: `chart` takes a vec2f and I passed one. I believe it was a knock-on of the unknown `pt` (A034): the three vanished when `pt` was typed, but I also changed that line in the same run, so I did not separate the two. It should not be reported after A034.
   - The `wb gpu` R002 messages show byte ranges (`4216..4718`), not line:column, so I could not find the sites. They should print line:column and the name of the capture.
3. **Fixes you wished the checker had offered:** the A034 fix above (offer `gpu (vec2f) -> vec4f` for a lambda in a surface's let); R002 for a captured `[T max n]` could name the alternatives (unroll, or encode the list as scalars) since no fix is given.
4. **Guesses:**
   - `Extent` is in the `view` package: settled (it imported).
   - `.middle` as `Anchor` member: settled (checked).
   - `st.efl == 0` compares f64 with a literal: settled (accepted).
   - A captured bool `plain` as a uniform: not settled by the pages; it lowered (no error), the uniforms table not read.
5. **Strains** and **gaps:**
   - STRAIN (2 in the file): a lambda in a let needs the full `gpu (vec2f) -> vec4f` type and its body sits above the node; I wanted it in place in `surface(...)`.
   - STRAIN: the frame (-12..12) must exceed the surface (-10..10) so the label sits outside the surface, so the picture does not fill the frame.
   - GAP: the list of surfaces captured as `[Optic max 16]` (R002, 21 findings, all from this and the `for o in optics` loop).
6. **What you reached for first:** GLSL-like `mix` on vec3f (used the core's, accepted); a `fract`/`smoothstep` from shade (used). I first wrote `.x` on a call result (`chart(...).x`) three times, then a local. I nearly wrote a float `%` for the grid lines and used `fract` instead (so no checker message). No integer cast needed.
7. **The `gpu` word:** written in a local let's function type (`let shader: gpu (vec2f) -> vec4f = (pt) => {...}`) and passed to `surface`. I tried first an untyped lambda in a let (A034). "The place says where the function runs, never the function" read as natural for a builder field, less so here, since a let is a place I had to type to make it one. Helper functions (`chart`, `seen`, `ray`) are plain `fn`s, no word.
8. **Refusals and fix-its:** R002 only (21 findings): "a value of type [Optic max 16] has no form on the GPU", "a loop over a list has no form on the GPU". No tip; no fix offered; it is the known gap. Cost 0 runs. No R001, R003 to R008 met.
9. **Wrapping operators:** not needed: the file uses no integers at all (floats and a loop over a list). I did not reach for a plain `+` on ints.
10. **Float to int:** not needed; I avoided it. The heavy line (every fifth) is found by `fract` on `g/5` rather than an integer cell index. Does floor, clamp, convert read as natural? I did not write it, so no verdict from use. From reading, it reads as natural enough to an integer user, but a float-only author never meets it. `vnoise`/`fbm` unused, so not tested.
11. **Params as uniforms:** `f32(p.fnumber.value)` into a local `soft`; `st.bfl` as `f32(st.bfl)`; the `efl` as a bool. I captured: `lens` (list), `bfl`, `plain`, `soft`. That a slider changes the number and not the shader was clear from `[gpu.f64]` and `[gpu.surface-redraw]`. I did not see the uniforms table (no draw succeeded past R002).
12. **The surface node and its pixel input:** rectangle -10..10 square in frame mm; the pixel's input is the center point in the surface's units (`[gpu.pixel]`), y up as the frame says (extent `y: .up`). I assumed the pixel is in image-plane mm with the axis at 0,0. The label is an `.text` with `at` below the surface. Guess: how the lifted layer and label interact at the frame edge; unverified on a screen.
13. **The `shade` package:** used `fract`, `smoothstep`. Looked for `mix` (the core's), a `step`, a `length`-free abs distance: none missing. Its doc comments were clear.
14. **What you would change:**
    1. MODULES/VIEWS: make `surface` accept the lambda's type from the surface's own parameter even when bound in a let (or document `gpu (vec2f) -> vec4f` in the VIEWS snippet).
    2. wb gpu: print line:column for R002.
    3. The VIEWS "extent" text: say plainly the frame must exceed the surface if labels sit outside it.
    4. MODULES: give an example of a loop that goes backward through a list (I needed front-to-back only because I used ray matrices; a reverse is not covered by `[gpu.control]`).
15. **Difficulty:** 3: the physics was the work; the checker itself cost one run. **Counts:** lens.bench 128 lines; GUESS 3, STRAIN 2, GAP 1.
16. **The drafts, rule by rule:**
    - gpu.word: clear (after A034).
    - gpu.flow: clear.
    - gpu.types: clear; the f64 fields of the surface list forced an f32 copy in the view, which I found by reading `[gpu.f64]`.
    - gpu.f64: clear.
    - gpu.literals: clear (`let g: f32 = ...` needed in a scratch).
    - gpu.control: unsure: `for o in optics` over a `[T max n]` is allowed by the page but refused today (gap).
    - gpu.loop-bound: not met.
    - gpu.traps / proven / whole: not met (no integers, no index).
    - gpu.uniforms / capture-whole: clear; I read each field into a let first.
    - gpu.pixel / surface / surface-attrs: clear.
    - gpu.surface-value: clear.
    - Expect from the finished checks on my file: R002 none (aggregates built); no R007 (no index, no division by a variable: `/ rb` and `/ n` are float, fine); R001 none (`st.efl == 0` compares an f64 outside the lambda, since `plain` is a bool computed in the view). Unsure: `abs(fract(...) - 0.5)` etc. all float, none expected. Unsure place: a `bool` capture (`plain`): I expect none.

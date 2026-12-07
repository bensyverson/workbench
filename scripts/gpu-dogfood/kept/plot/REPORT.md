# plot-sonnet report

1. **Runs:** 2.
   - Run 1: 0 KNOWN GAP, 3 REAL (A082, A002, A001) plus one task finding. I imported `Extent` and wrote the four sliders inline.
   - Run 2: 0 KNOWN GAP, 0 REAL, all passed (9 colors on the 24 grid).
2. **Misleading diagnostics:** None cost a run.
   - A082 "A path place takes a key path, not a computed value" appeared for `bind(target)`, where `target` was a `Path<f64>` parameter of my helper `slider`. The tip was right, but the page [path.value] says a path may be "passed to a function typed `Path<f64>`", so I expected that to work. Say which of the two the checker does, and that a parameter is refused in a `bind`.
   - A002 and A001 named `Extent` but the first said only "no type Extent". The second said `view` exports it, which was the fix. The first message should say that too.
3. **Fixes you wished the checker had offered:** an edit that adds `Extent` to the `use "view" { … }` braces. Also an edit for A082 that inlines the path.
4. **Guesses:** I made no `// GUESS:` marks. Untested assumptions:
   - `frame Plane: 2` (the syntax for dims; it checked).
   - A surface `y` is the rectangle's least y (bottom) in a y-up frame. The tools did not settle it. I did not inspect pixels at the corners.
   - `Param<f64>` builder fields take `param(1.0, in: 0.25...3.0)`; this checked.
   - The text hook interpolates `p.fx.value` directly; this checked.
5. **Strains** and **gaps:** none marked. The task needed no float-to-int step, no list index, no int `/`, so no known gap applied.
6. **What you reached for first:** `mix`, `fract`-style helpers from GLSL; I used the core `mix` on `vec3f` and `pmod` from shade. I did not reach for `%` on floats because the pages warn against it. No `step` or `smoothstep` was needed. No cast of float to int.
7. **The `gpu` word:** I never wrote it. The shader is a lambda `(pt) => { return bands(…) }` passed to `surface`, and the place gives it `gpu (vec2f) -> vec4f`. "The place says where the function runs" read as natural. The lambda calls top-level helper fns (`bands`, `wave`, `ramp`), which are checked by being called from it. I put the shader in the view, not the Program, because the sliders' values are read from the Program's params by the view into `f32` locals, so the lambda captures plain locals. I did not test a Program-held version.
8. **Refusals and fix-its:** no R code met. 0 runs cost.
9. **Wrapping operators:** not needed. All arithmetic is `f32`; I used no integers in the shader. I did not reach for `+%`.
10. **Float to int:** not asked. I avoided it by banding in floats: `floor(u)` stays a float and `pmod(k, 8.0)` picks the ramp cell, so no `int(...)` step and no `.clamped()`. This route is natural for this task. I did not exercise `vnoise` or `fbm`.
11. **Params as uniforms:** `let kx = f32(p.fx.value)` etc. in the view, then captured by the lambda. `wb gpu` printed four uniforms (`u_kx`, `u_ky`, `u_turn`, `u_w`), all `f32`. `--set shift=1.0` was accepted. "A slider changes the number, never the shader" was clear from the table. `turn` is computed in the view as `f32(pi) / 2.0 + f32(shift)`, and that is an `f32` sum of two narrowed reads, which was accepted.
12. **The surface node and its pixel input:** `surface(…, .(x: -4.0, y: -4.0, width: 8.0, height: 8.0))` inside an `.svg` in a framed view `Node @ Plane`, with `Extent(min: vec2(-4.0, -4.0), max: vec2(4.0, 4.0), y: .up)`. Units are data units, so the shader gets the plot's x and y directly and needs no conversion. Axes, ticks and labels are separate elements in the same `.svg`; the labels use `at:`, `dx`, `dy`. I did not check that the rectangle's `y` is the bottom edge, or how the lifted layer interacts with the axis lines (the lines are geometry; the page says the surface draws above geometry, so the axes lines may be hidden under the plot; I did not see the picture).
13. **The `shade` package:** used `pmod`. I wrote `fract`-like logic by hand (`u - floor(u)`) instead of importing `fract`, and the unused import `fract` remains in my `use`. Nothing unclear.
14. **What you would change:** (a) VIEWS.md `[path.value]`: say that a `bind` argument must be written as `p.<field>.value` in place, not a `Path` parameter. (b) VIEWS.md: show that `Extent` is imported from `view`. (c) The sliders: there is no pattern for a labeled slider helper, which the Path rule blocks, so each slider repeats four lines.
15. **Difficulty:** 2: the pages are clear and the shader side needed no workaround. `plot.bench`: 104 lines. GUESS 0, STRAIN 0, GAP 0 lines (the Path-parameter limit was a strain I did not mark).
16. **The drafts, rule by rule:**
   - [gpu.word]: clear.
   - [gpu.flow]: clear.
   - [gpu.f64]: clear (the narrowed reads were accepted).
   - [gpu.uniforms]: clear.
   - [gpu.capture-whole]: clear; I read each param into an `f32` local.
   - [gpu.pixel]: unsure (the y direction at row 0 and the rectangle's anchor were not checked on pixels).
   - [gpu.surface]: clear.
   - [gpu.traps]: not met (no integers).
   - [gpu.whole]: not used.
   - [path.value]: misled (A082 above).
   - [land.y], [land.at]: clear.

   **What I expect the finished checks to say about my file:** none; every operation is `f32` arithmetic, `floor`, `sin` and `min`, with no trapping operation, no loop in the shader and no int conversion. The only loop (`for i in -4 ..< 5`) is in the view, which is not a GPU function.

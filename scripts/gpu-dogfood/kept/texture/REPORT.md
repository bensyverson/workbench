# texture-sonnet report

1. **Runs:** 4 runs of check.sh (the 4th only re-confirmed "all passed").
   - Run 1: 4 KNOWN GAP (`f32 in` E001 x2, A057 x2), 0 REAL, but a FINDING: file lacks "at least two params (`Param<...>` fields of the builder)". I had written the sliders as top-level `let ... = param(...)` only. Added builder `Param` fields.
   - Run 2: 2 KNOWN GAP, 2 REAL (E001 "Unexpected `cell`; expected `}`" in the builder: I had fields on separate lines with no commas). Added commas.
   - Run 3: 2 KNOWN GAP, 0 REAL, "all passed".
   - Run 4: same, passed.
   Caveat: `wb gpu` never ran on my real file ("the file does not parse yet"). I made scratch-nr.bench (range taken off, `clamp` instead of `.clamped()`) and `wb gpu` refused it with 8 R007 (`int(cellX)`, `u32(<x>)` of `col & 0xffff` etc., and the same inside `vnoise`). A second scratch with float hashes in place of `ihash` and no `vnoise` drew fine (checked by hand, see 12).

2. **Misleading diagnostics:**
   - E001 "Unexpected `cell`; expected `}`. tip: Write `}` here." at the second builder field. Took it for a stray brace; real cause: builder fields need commas (`[settle.parser-choices]`: "separated by commas, newlines or not" read to me as "or" newlines). Should say "fields are separated by commas".
   - "lacks ... Param<...> fields of the builder": the task text says "a Program holds the settings ... as params" and "the params reach it as numbers the surface hands to the GPU"; it never says builder fields. I read it as top-level params ([param.slider]). One run.
   - `wb gpu --set <name>=<v>`: "cannot set `cell` to 0.3: H011 (Computed)" / "`cellSize` ... H011 (NoPlace)". I do not know what NoPlace means (the top-level `let` is a literal `param(0.5, in: ...)` yet NoPlace). Computed is understandable (`.cell(cellSize)` is not a literal). It should say which of the two spellings to use and what NoPlace means.

3. **Fixes you wished the checker had offered:** E001 on the builder fields: a fix-it inserting the comma. A057 `.clamped()` needs a place with a range: after the `f32 in` parse error it is noise (known gap), but it appears as a second error on the same line.

4. **Guesses:** only one in spirit, no `// GUESS` lines. Things I assumed without a mark: `frame Sheet: 2` needs a `///` doc (I wrote one); `Extent(min:, max:, y: .up)`; a `.svg` root holding only a `surface`; that `surface(p.picture, ...)` takes the builder field as shown in VIEWS.md; `vec2f / f32` and `vec3f * f32` work (they did); `vec2f - vec2f` and `length` on `vec2f` work (they did). A top-level `let ... = param(0.5, in: 0.1...1.5)` is `Param<f64>` and `.cell(cellSize)` is accepted by a `Param<f64>` field (it was). Tools settled all of these.

5. **Strains** and **gaps:**
   - STRAIN (1): a lambda in the Program's chain cannot read the builder's own Param fields (no `p` in the chain), so each slider exists twice: a top-level `let` the lambda captures and a builder field the same `let` is passed to (`.cell(cellSize)`). The check script demands the fields. I wanted `(pt, p) => ... p.cell.value`. Consequence found: `wb gpu --set` cannot move a slider that is passed to a field (H011 Computed), so I could not draw at another param value.
   - GAP (2 lines): `let cellX: f32 in -1000.0...1000.0 = floor(q.x).clamped()` and the same for y. (The `int(...)` and `u32(... & mask)` after them are R007 today too but I did not mark those; see 8.)

6. **What you reached for first:** `mix`, `step`, `smoothstep` from GLSL: I used the shade `smoothstep` (edge0, edge1, x as GLSL) and `min`/`max` for step. `fract(x)` as GLSL: shade has it (`fract2` for vectors). `mod` / `%` on floats: I went straight to `fract2` and avoided `%`. A GLSL-style `vec3(...)` constructors: wrote `vec3f(...)`. Nothing refused for any of these. I first wrote the cell hash as three `ihash` calls with `us +% 101`, which is a plain u32 wrapping add, fine.

7. **The `gpu` word:** once, on the builder field type `picture: gpu (vec2f) -> vec4f`. "The place says where the function runs, never the function" read as natural: the lambda is written plain in the chain, no `gpu` on it. I tried nothing else first.

8. **Refusals and fix-its:** R007 only, met on `wb gpu scratch-nr.bench` (and on every `int(...)`/`u32(...)`). Text: "`i32(<x>)` can trap (not whole or out of range), and the GPU cannot trap; it needs a proof it cannot, which is not built yet" and, from `wb bench check`, "A `gpu` function cannot use an operation that can trap (`int(cellX)`)... tip: write `+%`..., and keep ... a conversion to an integer where it cannot fail". The `wb gpu` message says "not built yet" (clear); the `bench check` tip does not name floor-clamp-convert, so a reader would not know the way out. The `u32(col & 0xffff)` was also refused although `[gpu.proven]` lists it (gap, same). No run was spent on these (the script put them in KNOWN GAP). Also the `bench check` on scratch-nr.bench reports R007 for `int(cellX)` only (one finding) while `wb gpu` lists 8, including ones inside `vnoise`.

9. **Wrapping operators:** `+%` read as natural and I used it once (`us +% 101`). I did not reach for plain `+` on integers because I had no integer arithmetic besides that; the trap table was only read. I needed integers only for the cell coordinates and the seed (hash input).

10. **Float to int:** I first wrote it exactly as the page says: `floor`, `.clamped()` into an `f32 in -1000.0...1000.0`, `int(...)`, then `u32(col & 0xffff)` for the hash input (the mask makes a negative column a nonnegative word). Is this route natural? **No, not as a task-writer: it is three ideas for one (the floor, a range type on a throwaway local, a conversion) and a mask to get from int to u32.** It reads fine as a rule once learned, but the page leaves out the common case, a floor-to-cell-index for a hash: an `ihash` that took an `int` (or `floor`/`cell(x)` returning a cell index) would remove all of it. `u32(col & 0xffff)` is also silent about wrapping columns past 65535 in sign-lost fashion: a person has to think. `vnoise` and `fbm` refused as the rules say (R007, eight spans, inside shade). I could not draw the picture with `vnoise` at all, nor the cells; check.sh's draw presumably substituted them.

11. **Params as uniforms:** `let size = f32(cellSize.value)` at the head of the lambda read well. The uniform table printed by `wb gpu` is clear (u_cellSize f32, u_seed i32, wb_resolution, wb_frame). "A slider changes the number and never the shader" was clear. I captured five: cell size, seam width, spread, seed, drift. Surprise: `wb_resolution` and `wb_frame` are extra uniforms I never wrote. The seed is an `i32` uniform that I use `& 0xffff`, so seeds 0...999 all fit. The duplication with the builder fields is the strain in 5.

12. **The surface node and its pixel input:** rectangle `x: 0, y: 0, width: 4, height: 3` in frame `Sheet` (a 4 by 3 sheet, y up, `Extent(..., y: .up)`). The pixel input is a point in sheet units, so a cell size of 0.5 is 0.5 units and the seam width is also in sheet units: this made the shader easy. y up: pixel row 0 is at the bottom (matches `[gpu.pixel]`). I verified in the scratch draw (8x6 grid) that colors are soft (about 0.43 to 0.90), differ per cell, and at an 80x60 grid pixel (0,0), a corner in the seam crossing, the color is 0.457, 0.462, 0.451, darker than interior (about 0.6). What I had to guess: that `wb_frame` is the surface rectangle in frame units (it printed 0 0 4 3), and that the lit center (2, 1.5) is computed by me from constants SHEET_W and SHEET_H (the shader does not know the extent, so the frame's numbers are written twice: STRAIN-ish, unmarked). No labels or axes needed.

13. **The `shade` package:** used `fract2`, `smoothstep`, `clamp`, `ihash`, `vnoise`. Looked for and did not find: `fract` was there but I did not need it; an `ihash` taking `int` or a ready `cell(p, size)`; a `step`; `mix` is the core's (stated). Unclear: whether `ihash`'s `f32(h)/2^32` could be exactly 1.0 (doc says yes); whether `vnoise` is in 0...1 exactly (doc "[0,1]"). `smoothstep` with equal edges gives nan (documented), which I avoid by `soft = half * 0.5 + 0.002`.

14. **What you would change:**
   1. Tell the task writer (MODULES.md `[param.slider]`/`[builder.param]`) how a Program lambda reads a Param field of its own builder, or let a gpu lambda take the Program (`gpu (vec2f, Texture) -> vec4f`); today a slider is declared twice.
   2. `wb gpu --set` should name the field's param (the `let`) when the field's argument is the let, i.e. it should follow `.cell(cellSize)` back to the literal.
   3. The float-to-int route: give shade an `ihash` for `int` cell indices (or a `cell` helper), so no author writes floor/clamp/convert/mask.
   4. VIEWS.md `[gpu.pixel]`: say plainly that a surface's `x, y` rectangle is the unit of the shader's input (it did say so); fine as is.
   5. LANGUAGE.md `[settle.parser-choices]`: builder fields need commas; say it in MODULES.md `[builder.decl]` too.

15. **Difficulty:** 2 of 5: the picture itself was easy once the helpers existed; the cost was in the builder-field/param shape and the untestable float-to-int part. **Counts:** texture.bench 114 lines; GUESS 0, STRAIN 1, GAP 2 (lines containing the words; the script's count may differ).

16. **The drafts, rule by rule:**
   - [gpu.word]: clear.
   - [gpu.flow]: clear.
   - [gpu.where]: clear.
   - [gpu.types]: clear (I used `f32`, `int`, `u32`, `vec2f`, `vec3f`, `vec4f`).
   - [gpu.literals]: clear; `0.6 + (r - 0.5) * sp` with f32 `r` took the f32 type with no suffix.
   - [gpu.f64]: clear (`f32(cellSize.value)`); a `f32(SHEET_W)` of a top-level `let ... : f64` also worked.
   - [gpu.traps]: clear as table; the `u32(col & 0xffff)` route is listed under [gpu.proven] but refused today (known gap).
   - [gpu.proven]: unsure: I wrote `u32(col & 0xffff)` with `col: int`, a negative column: the mask gives 0...65535, fine by the rule; I expect it passes once built.
   - [gpu.whole]: clear as a recipe, misled-by-absence as a task need (see 10).
   - [gpu.uniforms]: clear.
   - [gpu.capture-whole]: not needed: I captured only top-level lets, no state.
   - [gpu.pixel]: clear.
   - [gpu.resolution]: clear.
   - [gpu.surface], [gpu.surface-attrs], [gpu.surface-value], [gpu.surface-redraw]: clear.
   - [gpu.loop-bound], [gpu.agree]: not relevant to this file.
   - [param.slider] / [builder.param]: misled: see 5, 14.
   **What I expect the finished checks to say:** for the two `int(...)`: none, if `floor(...).clamped()` into `f32 in -1000.0...1000.0` is accepted; for `u32(col & 0xffff)`: none; for `vnoise`: none once the `proof` leaf lands, since `vnoise` clamps with `clamp` (not `.clamped()`) before `int(cx)`: **unsure, I expect R007 inside `vnoise` still** because the code in shade's file uses `clamp` which `[gpu.whole]` says is no proof; the draft note says it becomes `floor(...).clamped()`. For the `Texture` builder with Param fields and a gpu field: none expected. `Extent(... y: .up)` in a view: none.

# gpu-dogfood

The dogfood of the GPU drafts (leaf `R8nM9C`): blind legs write a picture computed per pixel on the GPU, from the drafts of [the `gpu` function and the `shade` package](../../kit/bench/MODULES.md) ("GPU functions (draft)") and [the `surface` node](../../kit/bench/VIEWS.md) ("A GPU surface (draft)"). Three tasks, two of them not games: **a patchwork texture** from a description (`texture`: cells colored from their coordinates and a seed, seams, a light falloff, then a drift of noise; the Program holds the shader as a field, which writes the `gpu` word on a type), **Lens Bench's per-pixel view** (`lens`: a test chart seen through the lens, each pixel's ray through the surfaces, which captures a list of records) and **a plot of a function of two variables as color bands** with sliders (`plot`: the band of a value, which is a float to an integer). Process: [project/dogfooding.md](../../project/dogfooding.md). Built after [bench-view-dogfood](../bench-view-dogfood/README.md), whose lens fixture it reuses.

**A departure from the leaf's text.** The leaf says a leg gets `kit/START.md` and `kit/API.md`. They teach the retired JavaScript kit and are not given: a leg reads `README.md`, `LANGUAGE.md`, `MODULES.md` and `VIEWS.md` of `kit/bench/`, with `rules.md`, its task and its folder. **And `wb check` is not the script's checker**: it judges a workbench file and refuses any other ("no workbench"); the `gpu` subset's R codes are the checker's, so the script runs `wb bench check` and `wb gpu`.

**The gaps, and why the script lists them apart.** The drafts name what is not built (MODULES.md, "What does not check yet"), and today a leg cannot avoid them: `f32 in <lo>...<hi>` does not parse (E001) and `.clamped()` does not lower, so the route for a float to an integer (floor, then clamp, then convert, `[gpu.whole]`) cannot check; every trapping operation, a conversion or a list index among them, is refused R007 unproven, so `vnoise` and `fbm` of the `shade` package refuse; and a record or list in a shader is refused R002 (`wb gpu`'s text; `wb bench check` does not say it). `gpu-check.mjs` prints these as KNOWN GAP and fails only on a REAL finding (an `f64`, a float `%`, a `while`, an integer `+` that wants `+%`, a `u32` index, a name that is not defined, and so on), and **checks a shadow copy** when an `f32 in` stops the parse, so the rest of the file is still checked. A leg that follows the page to the letter therefore ends with KNOWN GAPs and no picture from `wb gpu`: that is the data ("whether float to int by floor, clamp, convert reads as natural", the leaf's open question) and the leg's report section 10 asks it plainly. If the question goes to Ben (the bench-gpu plan's question 3), the answer is in those sections.

## Files

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the brief, one fenced block; `setup.sh` fills it for a leg and writes `legs/<leg>.prompt.md` |
| `rules.md` | the rules, the known gaps said plainly, the work loop and the report's sixteen sections (a per-component one for each of the leaf's items) |
| `tasks/texture.md`, `tasks/lens.md`, `tasks/plot.md` | the tasks, in words with no syntax and no example code |
| `kits/<task>/kit-check.bench` | `use`s the packages of the kit: check.sh checks it. `setup.sh` copies `kit/bench/packages/shade` into every leg (it is on disk, not built in) and, for `lens`, the stage 3 fixture `lensbench` from `../bench-view-dogfood/kits/lens/` (one copy of each; edit the originals, and run `bench-view-dogfood/rehash.sh`) |
| `setup.sh <texture \| lens \| plot> <model>` | makes `legs/<task>-<model>/`, writes `.kit.sha256` and `legs/<task>-<model>.prompt.md`; builds `wb` once if none exists (about 0.2 s otherwise) |
| `check.sh <leg folder> [<grid>]` | the kit's files unchanged (sha256); every other top-level `.bench` (not `scratch-*`) checks; then `gpu-check.mjs` (grid 24 by default) |
| `gpu-check.mjs` | `wb bench check` and `wb gpu --pixels` on the leg's file (one run for each Program the file declares when there are several; for `lens`, the fixture's first), the sorting into KNOWN GAP and REAL, a **flat-picture check** (fewer than two different colors on the grid fails), the uniforms table, and the task's shapes from the text (a `surface` in a `pub ui`; two params, and the `gpu` word for `texture`, two `bind` sliders for `plot`, the f-number's `.value` and `use "lensbench"` for `lens`) |
| `legs/<task>-<model>/`, `legs/<task>-<model>.prompt.md` | each leg's file and `REPORT.md` (saved by the main thread), and the brief; neither exists until `setup.sh` makes it |

## Dispatch

1. Build `wb` once: `cargo build -p wb-cli --release` in the main checkout (the legs share `target/release/wb`; `$WB` overrides it; `check.sh` falls back to `target/debug/wb`). A binary older than the checkout lacks `wb gpu` or its refusals.
2. `scripts/gpu-dogfood/setup.sh <task> <model>` for each leg: Sonnet on each task and at least one Haiku, never Opus. For example `setup.sh texture sonnet` makes `legs/texture-sonnet/` and `legs/texture-sonnet.prompt.md`.
3. Start each agent with the text of that `.prompt.md` as its whole brief.
4. Save each final message as `legs/<leg>/REPORT.md`. Run `check.sh` on each folder yourself: a leg that says it passed and did not is a finding. Keep the best leg of each task under `kept/` (make it).

## Reading the legs

Per [dogfooding.md](../../project/dogfooding.md): a leg's guess is friction in our context, not a spec; diverge before converging (behaviors wanted, five or more options each, then converge). Count `GUESS:`, `STRAIN:` and `GAP:` lines (`grep -c`), and read what the leg wrote at each gap against the page's route: the size of the massage needed to make a leg's float to an integer match `[gpu.whole]` is a finding. Draw the picture on a screen from the legs that lower (`scripts/gpu-parity`), not only on the interpreter's grid. Findings go in a dated doc under `project/`.

## What could tilt it

- **The legs are told the gaps** (rules.md), so a leg that finds `f32 in` unparsed has been warned. What the dogfood asks is whether the route reads as natural, not whether a leg discovers the gap; a leg that writes `int(<x>)` bare is a finding on the page.
- **The check script's gap rule is by message text** (a quoted `int(`, `u32(`, an index, "no form on the GPU"), so a new refusal or a reworded one lands in REAL until `gpu-check.mjs` learns it; read REAL lines as possibly a gap before blaming a leg.
- **The lens task needs a list capture and f64 fields in the fixture** (`Surface` has `f64` fields and the list has `max 16`), so the leg must narrow every field to `f32` into a record the GPU has no form for yet: it ends at R002 whichever way it goes. The reading is in its report, not its picture.
- **`wb bench check` stops at the first parse error** and reports the trapping operations of only some functions per run (three of five in a probe), so a leg may need more runs than the file has problems.
- **Nothing here puts pixels on a screen**: the grid is the interpreter's, and a surface the GPU refuses draws nothing in the page.

## Traps

- **`wb check <file>` says "no workbench"** → it is for workbench files; use `wb bench check <file>` for a Bench file's findings, R codes included. (confirmed 2026-12-07)
- **`check.sh` says "building wb"** → there is no `target/release/wb`; build it in the main checkout, or set `WB`. In a worktree, `CARGO_BUILD_JOBS=8 cargo build -p wb-cli --bin wb` makes `target/debug/wb`, which `check.sh` then finds. (confirmed 2026-12-07)
- **`use "shade"` is "No package named `shade`"** → it is on disk, not built in: `setup.sh` copies it into the leg's `packages/`; a scratch file outside the folder needs the same. (confirmed 2026-12-07)
- **"lacks at least two params (`Param<…>` fields of the builder)" for a file with `param(…)` lets** → `gpu-check.mjs` counts the text `Param<`, so an unannotated `let <x> = param(…)` fails it and an annotated one passes; a leg made every slider a builder field too. Count `param(` and say "params" when this is fixed. (confirmed 2026-12-07)
- **The filled `.prompt.md` names the main checkout's paths** (`/Users/ben/git/workbench/…`) → set a leg up in the main checkout after this kit is merged. (confirmed 2026-12-07)

## Runs

- **Kit proof, 2026-12-07 (debug `wb`, worktree of commit `fc362ac1`):** `examples/fields-live/fields.bench` as a `plot` file draws 4 colors on the 24 grid and passes (it has the three params and sliders the task asks two of); a `texture` file with a `let c: f32 in 0.0...7.0 = floor(x).clamped()` exits 1 with 2 KNOWN GAP (E001 at `in`, A057 on the shadow copy) and the two shapes it lacks; a `lens` file over the fixture (`fract` of the pixel and the f-number's `.value`) draws 168 colors and passes; the same without importing `fract` exits 1 with REAL A001; a file that captures a record exits 1 for its missing params and lists 4 R002 as KNOWN GAP from `wb gpu`.
- **Legs, 2026-12-07 (batch with bench-page-dogfood; findings in [the findings doc](../../project/2026-12-07-actions-audio-gpu-dogfood-findings.md)):** `texture-sonnet`, `texture-haiku`, `plot-sonnet` and `lens-sonnet` all passed `check.sh` (4, 2, 2 and 4 runs; difficulty 2, 3, 2, 3). Only `plot` drew a picture; the two texture legs ended at E001 on `f32 in` and R007 on the conversions, and `lens` at 21 R002 on a captured `[Optic max 16]`. The shape rule counts the text `Param<`, which sent `texture-sonnet` to declare every slider twice (see Traps). Kept: `kept/texture/`, `kept/lens/`, `kept/plot/` (the Sonnet legs, each with its report).

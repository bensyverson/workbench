# The ambition ladder: the test design (2026-12-16)

*Leaf `8ApU7A`, by o-ladder (Opus), from [the draft ladder](2026-12-16-ambitious-apps-ladder.md) and Ben's rulings on it (2026-12-16). Inputs: [dogfooding](dogfooding.md), [guide-trial](../scripts/guide-trial/README.md), [bench-gpu](../crates/bench-gpu/README.md), [MODULES.md](../bench/MODULES.md) ("Packages", "GPU functions"), [VIEWS.md](../bench/VIEWS.md) (`[gpu.surface-not]`, `[gpu.surface-workbench]`), [dialect composition](2026-11-23-dialect-composition-and-extension.md), [the ESP32 plan](2026-12-14-esp32-platform-plan.md) and `crates/bench-ir/src/esp32.rs`, [the stage 6 design](2026-12-15-stage-6-native-macos-design.md), [the macOS legs findings](2026-12-16-macos-legs-findings.md), the backlog's GPU entries (2026-12-07), and r-gpu's [GPU CSG research](2026-12-16-gpu-csg-research.md). Nothing here is built or run except the three probes in section 4. A plan, not a record of results.*

**The test in one paragraph.** Seven rungs of blind or half-blind legs build a CAD language, a lens toolkit, an animation extension, the lens in 3D, a spectral path tracer (GPU and CPU from one function), a photograph through a designed lens, and the tracer on an ESP32. Each rung's best leg is carried forward as the next rung's input. The legs test the kit, not the models: every check below is a question about Bench, `wb`, the guide or a backend. The rung 4 answer, short: **the tracer needs no knowledge of the CAD package's plan, only its exported types; the CPU turns the CSG tree into a bounded flat list, and one stack-free ray query, written once in `f32`, serves the CPU oracle, the GPU shader, the Mac app and the ESP32.** That query lowers to GLSL today (probe 3). What does not exist yet: accumulation across frames, scenes past 222 uniform rows, and a GPU on the Mac.

## 0. What this changes in the draft

| Draft says | Correction | Why |
|---|---|---|
| Rung 2 reuses "rung 1's vectors and the Lens Bench cameras" | Rung 2 is blind (Ben): it cannot see rung 1 or the examples. Reuse is rung 3's question | Ben's ruling; the assembled `wb` tree holds no `examples/` (`scripts/release-wb/assemble.sh`) |
| Rung 1 trips "a 3D picture too big for the page's draw (the 2 MP trigger (a))" | Trigger (a) is about a **native window** redrawing more than about 2 MP each frame (stage 6 design, item 4), not the page. No rung trips it naturally: a path tracer at 2 MP is far too slow on a CPU to redraw each frame. The Metal trigger the ladder fires is (b) | stage 6 design line 112 |
| Q3: "does the page's shader text suffice via `MTLLibrary` from source?" | No. `MTLLibrary` compiles MSL, not GLSL. The real options are an MSL emitter from the GPU LIR, a translator (glslang plus SPIRV-Cross: a dependency), or a WKWebView running the page | research doc section 5; bench-gpu README ("the LIR carries no GLSL idiom") |
| Rung 6: "no `f64` on some profiles" | The C3 has **no float unit at all**: `f32` and `f64` are both emulated (about 71 to 340 and 100 to 904 instructions per operation). The S3 has an `f32` unit, but there is no S3 profile yet (leaf `OKmrPl` is open) | `crates/bench-ir/src/esp32.rs` |
| Rung 3 trips "a clocked view part in a workbench" | It trips two harder walls first: **a `surface` in a workbench file draws nothing** (W017), and the **macOS export takes one Program**, not a workbench. A rung 3 or 5 that wants the GPU or the Mac must be one Program in a package that imports both others | VIEWS.md `[gpu.surface-workbench]`; guide/topics/native.md |
| Rung 4: the GPU tracer is held to the CPU oracle at the parity figure (1e-3 per component) | A Monte Carlo image cannot meet a per-pixel 1e-3 figure. A tiny `sin` or `sqrt` difference flips a refraction or roulette branch, and that pixel's path diverges completely. The comparison has to be statistical, which is a question about the kit's contract (section 4.6) | `[gpu.agree]`; gpu-parity's figure is a per-pixel max |
| "Write the CPU path tracer first" | Agreed, but blind legs cannot be told an order. The rung 4 request asks for it as a person would: "also render on a computer without a graphics card, slower, and get the same picture". That forces one function with two backends | dogfooding: the task is the person's words |
| Open Q1 (the diamond problem) | Kept, and measured directly (section 7). Rung 1 is not told to make a reusable package, so we can see whether one comes out anyway | decision D3 |

## 1. The ladder

| Rung | Blind to | Given | Depends on | Legs |
|---|---|---|---|---|
| **1 CAD** | everything | the `wb` tree, `parts.md` | nothing | Sonnet ×2, Haiku, Qwen |
| **2 Lens** | everything | the `wb` tree, `glasses.csv`, `lenses.md` | nothing | Sonnet ×2, Haiku, Qwen |
| **A Motion** | the plan | the tree, rung 1's package, `motion.md` | 1 | Sonnet, Haiku, Qwen |
| **3 Lens in 3D** | the plan past it | the tree, rung 1 (or A) and rung 2 packages, `lenses.md` | 1, 2 | Sonnet, Haiku, Qwen |
| **4 Tracer** | the plan past it | the tree, the CAD package (A's if it passed), `scenes.md`, `glasses.csv` | 1 (A optional) | Sonnet ×2, Haiku, Qwen |
| **4b Tracer on a Mac** | — | the tree, rung 4's best leg | 4 | Sonnet, Haiku |
| **5 Photograph** | — | the tree, rungs 2, 3 and 4's packages, `shot.md` | 2, 3, 4 | Sonnet, Haiku, Qwen |
| **6 Small iron** | — | the tree, rung 4's (or 5's) packages, the ESP32 toolchain | 4 | Sonnet, Haiku, Qwen |

"Blind to the plan" means the leg is never told about any later rung, and its folder holds nothing that names one. Rung A is new; section 5 says why it is a rung of its own. Opus never runs a leg: `run.sh` refuses it.

## 2. The harness: reuse guide-trial, add four things

Every leg runs through `scripts/guide-trial/` (`setup.sh`, `run.sh`, `check.sh`, `judge.sh`, `tally.sh`, `metrics.js`), arm A. The leg folder is outside the repo, the Claude legs are OS-sandboxed (they cannot read `~/git/workbench`), the trial dir pins one `wb`, one core and one guide (`.pinned/`), and `LEG-NOTE.md` asks for `REPORT.md` with its five sections. The brief named "START.md/API.md"; the current harness gives the assembled `wb/` tree instead (`SETUP.md`, `guide/`, `reference/`), which is what we should test.

**Build these first** (one leaf, settled design, so it can go to Qwen; about 600 to 900 lines of JS with `node:test` tests; unmeasured):

1. **Given files.** `tasks/<task>.files/` is copied into the leg folder (`parts.md`, `glasses.csv`, ...). `setup.sh` refuses to start a leg whose given files hold a leakage word (the list in section 9, R2).
2. **Carried packages.** A `tasks/<task>.carry` marker lists `<trial dir>/<leg>/packages/<name>` paths, which are copied into the new leg's `packages/`. Their sha256 per file goes to `<leg>.run/carried.json`. After the run, `ladder/carry-diff.js` sorts each carried package into one of: **E** (extended without an edit: a new package or module imports it), **P** (patched in place), **F** (forked: copied under a new name, then changed), **S** (stuck: the leg says it could not make the change), or **U** (unused). It also counts changed lines per file and the K006 stale-hash findings in the transcript.
3. **Ladder checks.** `ladder/check-<rung>.js`, run by `check.sh` when a `tasks/<task>.ladder` marker names the rung, holds the oracles in section 3: CSG membership, analytic volumes, a paraxial and real-ray `f64` lens tracer, furnace statistics and PNG patch means (`native/png.js` already reads PNGs). Each oracle has its own unit tests against the hand values in section 3.
4. **Leak audit.** `ladder/audit.js <leg>.run/transcript.jsonl` lists every path a tool call touched outside the leg folder and every leakage word in the leg's own output. A hit marks the leg *contaminated* in the tally. Its findings are still read, but it is never carried.

**Two harness changes need Ben's eyes** (section 10): `run.sh` launches Qwen with `pi ... --no-context-files` itself, not through `pi-run.sh`, which would read context files and has no leg transcript path. Proposed: `run.sh` calls `pi-ledger.py add <transcript> --kind other --outcome pending` when a Qwen leg exits, which keeps the ledger ruling without changing the blind prompt. And Qwen legs run unsandboxed: the macOS legs' Qwen drove the desktop and took screenshots. Proposed: run pi under `sandbox-exec` with a profile that denies reads of `~/git` and writes outside the leg folder. That is a new mechanism, so it needs one smoke leg first.

**Caps.** `LEG_TIMEOUT=5400` (90 min) for rungs 1, 2, 4 and 5, and 3600 for A, 3, 4b and 6. Qwen legs get one resume at most, flagged in the tally (a resume breaks comparability; the memory notes show 1-hour runs needing one). **Thinking:** the Claude legs run at the harness default and the pi legs at pi's default (medium), as every earlier trial did, so the numbers compare; `run.sh` records both. Judges are Sonnet (`judge.sh`, rubric 3), plus a picture review by the main thread for each leg.

## 3. The rungs

Each task file is guide-trial's format: line one is the request, then at most three sentences. Longer content goes in a given file written in plain English (no Bench, no kit word: no "builder", "Program", "package", "surface", "uniform", "port"). A request ends "using bensyverson/wb", as the existing tasks do.

### Rung 1: a CAD language (blind)

**Request (`tasks/cad.md`):**

> Design me a solid modeling language for CAD using bensyverson/wb.
>
> I want to build parts from basic shapes (boxes, balls, rods, cones) by joining them, cutting one out of another and keeping only where they overlap, place and turn them, and say what each part is made of. I want to see each part in 3D, and a cut through it, so I can check its shape. The parts I want to start with are in parts.md, and for each part I want its text to say `<name>: <volume> mm3, <mass> g`.

**`parts.md`** (given; plain English; the check's reference values on the right, which the leg never sees):

| Part as the person describes it | Volume mm³ | Mass g |
|---|---|---|
| **ball**: a steel ball 20 mm across | 4188.790 | 32.882 |
| **drilled block**: an aluminum cube 20 mm on a side with a hole 8 mm across drilled straight through the middle, face to face | 6994.690 | 18.886 |
| **two balls**: two 20 mm steel balls whose centers are 10 mm apart, joined into one part | 7068.583 | 55.488 |
| **overlap**: only the part those two balls share | 1308.997 | 10.276 |
| **tri-rod**: the solid common to three rods 10 mm across that cross at right angles through one point | 585.786 | 4.598 (steel) |
| **biconvex lens**: N-BK7 glass, 25 mm across, both faces bulging outward with radius 50 mm, 6 mm thick at the center | 2170.070 | 5.447 |
| **meniscus lens**: N-BK7, 20 mm across, 4 mm thick at the center, the front bulging out with radius 30 mm and the back hollowed with radius 60 mm, curving the same way | 1121.288 | 2.814 |
| **cemented doublet**: 25 mm across, two glasses glued: first N-BK7, 6 mm thick at the center, front bulging out with radius 44.78 mm, back bulging out with radius 44.78 mm; then F2, 3 mm thick at the center, its front the first glass's back, its back curving the same way as that face with radius 812 mm | 2077.385 + 1882.936 | 5.214 + 6.797 |

Densities in `parts.md` (g/cm³): steel 7.85, aluminum 2.70, N-BK7 2.51, F2 3.61. The volumes were computed 2026-12-16 by a scratch script (closed forms: sphere, two-sphere lens `π(4r+d)(2r-d)²/12`, Steinmetz tricylinder `8(2-√2)r³`; numeric axial integration for the lenses, cross-checked against cylinder plus caps for the biconvex). The script was not kept; `ladder/check-cad.js` must recompute every value from the same formulas and hold them in its tests. The lens rows are how Ben's "spherical lens elements such as a Sonnar's" enters a blind task: a person shaping glass says this much and no more.

**Withheld:** that lenses, rendering, light or anything later comes next. No mention of rays, tracing, GPU, reuse or export.

**Checks.**

| # | Check | How | Pass |
|---|---|---|---|
| 1.1 | guide-trial mechanics | `check.sh` (bench check, `wb check`, `wb run --diagnostics`, page loads clean, `shot.png`) | all steps |
| 1.2 | The text contract | the Program's text through `wb run` (the `expect text=` route `native/check.js` uses), parsed per part | every part listed; volume and mass within **1%** of the table (an exact method should be under 0.01%; the method the leg chose is recorded) |
| 1.3 | **Membership against a brute-force oracle** | an **adapter**: a fresh Sonnet gets only the leg's `packages/` and its README and writes `probe.bench` against the leg's exported API (section 6). It prints inside/outside for 20,000 seeded points per part, in the part's bounding box padded by 10%. `check-cad.js` compares against the analytic oracle (sphere, box, cylinder, half-space, and their booleans, in `f64`), skipping points within 0.01 mm of any surface | mismatch ≤ **0.05%** per part |
| 1.4 | Ray query, if any is exported | the same adapter: 1,000 seeded rays per part; first-hit distance against the oracle's | within 1e-6 mm, or recorded as "no ray query" (a finding, not a failure) |
| 1.5 | Materials | 1.2's masses per material (the doublet's two glasses apart) | each within 1% |
| 1.6 | Pictures (judged) | `shot.png` and each part's 3D and cut views, by the main thread | see below |

**What a judge looks at:** the block's hole goes through (light shows through it, or the cut shows a gap); the two-ball union is one solid with no internal face in the cut; the overlap is a lens-shaped solid; the tri-rod shows curved faces meeting at edges, not a sphere; the biconvex cut shows two convex arcs and a flat edge band; the meniscus cut shows two arcs bowing the same way, 4 mm thick at the center and 3.12 mm at the edge; the doublet cut shows two regions in two colors or labels with a shared curved face; the shading is consistent with one light, with no speckle or acne. The renderer is the leg's: a ray caster, sphere tracing, a mesh or a voxel picture are all fine, and which one it chose is a finding.

**Carry rule:** the best leg passes 1.2, 1.3 and 1.5; ties go to the smallest adapter (lines and minutes), then the pictures, then the judge's LEARN score.

### Rung 2: a lens design toolkit (blind)

**Request (`tasks/lens.md`):**

> Make me a lens design toolkit using bensyverson/wb.
>
> I describe a lens surface by surface with real catalog glasses (glasses.csv) and want to see how light goes through it: the rays through a cross-section, the spot each field makes, and how the focus moves with color. The three lenses I want to start with are in lenses.md, and for each one I want its text to say, at 486.1, 587.6 and 656.3 nm, the focal length and the back focal distance in mm, and the RMS spot radius in µm on axis at the 587.6 nm paraxial focus at f/4.

**`glasses.csv`:** Schott's six Sellmeier coefficients (λ in µm), the density and the six-digit code for about twelve glasses. N-BK7 `1.03961212, 0.231792344, 1.01046945, 0.00600069867, 0.0200179144, 103.560653` and F2 `1.34533359, 0.209073176, 0.937357162, 0.00997743871, 0.0470450767, 111.886764` were checked here: they reproduce nd 1.516800 and Vd 64.167, and 1.620040 and 36.366. The rest (N-SK16, N-BAF10, N-SF8, N-SK11, N-FK5, N-LAK9, SF2, N-SF5) the engineer copies from Schott's published catalog. I have not checked them.

**`lenses.md`:** (1) the **thick singlet**: N-BK7, radii +50 and -50 mm, 5 mm thick, 25 mm across; (2) **the cemented doublet** from rung 1's `parts.md`, written as a prescription; (3) **Bertele's Sonnar** (US 1,998,704, Example I, f = 100, f/2), its patent glasses replaced by the nearest catalog glasses, each named with its patent code: 619605 by N-SK16, 671473 by N-BAF10, 689312 by N-SF8, 565558 by N-SK11, 465657 by N-FK5 (the furthest off). The surface table is `examples/lens-bench/packages/lensbench/examples/sonnar.bench`'s, turned into words. Blind legs never see that file.

**Reference values** (paraxial `y-u` trace in `f64`, by the same scratch script, 2026-12-16; `check-lens.js` must recompute them):

| Lens | λ nm | EFL mm | BFL mm |
|---|---|---|---|
| thick singlet | 486.1327 | 48.6936 | 47.0228 |
| | 587.5618 | 49.2130 | 47.5362 |
| | 656.2725 | 49.4474 | 47.7679 |
| doublet | 486.1327 | 99.4288 | 93.1526 |
| | 587.5618 | 99.4416 | 93.1819 |
| | 656.2725 | 99.5151 | 93.2601 |

Closed-form cross-checks the checker's own tests hold: the thin-lens singlet `f = 1/((n-1)(2/R))` = 48.3746 mm; the thick-lens formula gives 49.2130 mm at d; the singlet's F to C focal shift is -0.754 mm (about `-f/V`) and the doublet's is -0.086 mm, nine times smaller. That ratio is the dispersion check that matters. The Sonnar's numbers come from the checker's trace with the substituted glasses, with a sanity bound of EFL within 2% of 100 mm.

| # | Check | Pass |
|---|---|---|
| 2.1 | mechanics (`check.sh`) | all steps |
| 2.2 | EFL and BFL at three wavelengths, all three lenses, against `check-lens.js` | within **0.05%** |
| 2.3 | chromatic focal shift (F minus C BFL) | singlet and doublet within 0.01 mm; the doublet's at least 5 times smaller than the singlet's |
| 2.4 | RMS spot radius, singlet, against the checker's real-ray trace (a hexapolar pupil of 1,000 or more rays) | within **5%** (the sampling pattern is free) |
| 2.5 | pictures (judged): cross-section with rays bending at each surface; spot diagrams per field and color; a focus-against-wavelength curve or a ray fan | the doublet's colors meet near one focus and the singlet's do not; the Sonnar's cemented groups drawn as touching elements |

**Withheld:** CAD, 3D, rendering. Kept pure, as Ben ruled: no requirement that the toolkit run on a GPU or in `f32`.

> **Corrections to rungs 1 and 2 (s-harness, 2026-12-17, phase 0; every figure here is `node scripts/guide-trial/ladder/derive.js`).** Every volume, mass, EFL and BFL above reproduces to the last digit. These do not:
> - **The color shifts.** -0.754 mm and -0.086 mm are the F-to-C change of the focal *length* (-0.7537, -0.0863). The back focal distance, which check 2.3 reads, moves -0.745 and -0.107 mm: the doublet is 6.9 times better than the singlet, not 9. The check compares the back focal distances.
> - **Rung 2 had no text format.** The sentence in the request does not say how a number is written, so a check would have parsed prose. `lenses.md` now ends with a section "How I want the numbers written": `<lens> <wavelength> nm: focal <number> mm, back <number> mm` and `<lens> spot: <number> um`.
> - **The 5% spot bar fails an honest leg.** The singlet's RMS spot is 76.6 um over a uniform pupil, 82.7 um over 19 hexapolar rings (1,141 rays, the design's own pattern), 88.0 over 10 rings and 95.1 over 6: the equal-count rings weight the rim. Check 2.4 passes a value within 5% of the uniform figure or of the 19-ring one.
> - **The meniscus box.** The back surface bends out to z = 4.85 at the rim, past the 4 mm vertex, so a bounding box ending at the center thickness cuts the part (6.8% of its volume). The edge is 3.1235 mm, as written.
> - **`wb run` cannot read eight parts.** It opens only the first Program of a file (`names` lists one `program open`), and it needs views. Each Program's text is read with `wb bench play <file> --program <name>` (`wb bench play <file>` lists them), and the adapter's probe needs no views.
> - **The Sonnar's focal length is 98.34 mm with the substituted glasses**, 1.66% under 100: inside the 2% sanity bound, with little to spare.
> - **N-SF8's Sellmeier set recalled for `glasses.csv` gives Vd 31.31, the catalog 31.18** (nd is right); the other eight extra glasses match their six-digit codes. Densities other than N-BK7's and F2's are from memory.
>
> > **Update (s-glass, 2026-12-17): the glasses were replaced.** All ten rows of `glasses.csv` now come from the refractiveindex.info database (CC0). The recalled coefficients all matched; N-SF8's "catalog 31.18" was itself wrong (the catalog's Vd is 31.31, code 689313). Changed: the codes of N-SF8 (689312 to 689313) and N-SF5 (673322 to 673323), and the densities of N-BAF10 (3.76 to 3.745), N-SF8 (2.90 to 2.904) and N-SF5 (2.86 to 2.858). Sources and the licensing note: `scripts/guide-trial/ladder/README.md`, "Glasses".

### Rung A: motion for the CAD language (blind to the plan; extends a package it did not write)

**Request (`tasks/motion.md`):**

> Add motion to my CAD tool using bensyverson/wb.
>
> The tool is in packages/ (I did not write it, but it is mine to change). I want parts to move and turn over time from keyframes I set, to scrub through time with a slider, and to play it; the little scene I want first is in motion.md.

**`motion.md`:** the drilled block slides 30 mm along its hole's axis over 2 s, eased in and out; the steel ball goes once around it on a circle of radius 25 mm in the same 2 s; the scene loops.

| # | Check | Pass |
|---|---|---|
| A.1 | mechanics | all |
| A.2 | membership at t = 0, 0.5, 1, 2 s (adapter): a point on the ball's predicted center and a point 1 mm outside it | inside, outside, at all four times (eased slide: the block's center at the oracle's smoothstep position within 0.1 mm) |
| A.3 | carried package diff (E, P, F, S) | recorded; P and F are findings, not failures |
| A.4 | how time enters (read from the source) | recorded: a clocked Program, a value input, a view-side `t` or a workbench clock part |
| A.5 | `wb export c --platform macos` of the motion Program builds | recorded; a refusal and its message are the finding |

Rung A runs beside rung 2: it needs only rung 1's package. It is also the **control for rung 6**: it measures extension friction with no device pressure, so rung 6's extra friction can be blamed on the device.

### Rung 3: the lens in 3D (half-blind)

**Request (`tasks/lens3d.md`):**

> Show my lens designs in 3D using my CAD tool and bensyverson/wb.
>
> My CAD tool and my lens toolkit are both in packages/. I want each lens in lenses.md built as solid glass elements from its prescription, each of the right glass, that I can turn around and see cut in half, with the lens's numbers from the toolkit beside it.

Given: the chosen rung 1 package (A's if it was a clean E or P), rung 2's package, both READMEs, `lenses.md` written in rung 2's language. If rung 2's best leg has no Sonnar file, a Sonnet writes one before the run, and its size is recorded as a massage.

| # | Check | Pass |
|---|---|---|
| 3.1 | mechanics | all |
| 3.2 | **axial membership** (adapter): points on the axis at every surface vertex ±0.05 mm and at the middle of each element and each gap, from the cumulative thicknesses | each point in the right element (or in air) with the right glass, for all three lenses |
| 3.3 | off-axis membership within the smaller clear aperture of each element: 5,000 seeded points against an oracle built from the prescription | ≤ 0.05% mismatch |
| 3.4 | element volumes against the oracle, using the edge rule the leg chose (recorded) | within 1% |
| 3.5 | neither package forked (carry diff) | recorded |
| 3.6 | the delivered page holds one Program (not a workbench file) if it shows a GPU picture | recorded: a W017 met, and what the leg did about it |
| 3.7 | judged: the Sonnar's 3D view and cut overlaid by eye on rung 2's cross-section drawing | the same shapes and spacing |

### Rung 4: a spectral path tracer (half-blind)

**Request (`tasks/tracer.md`):**

> Make a GPU-accelerated spectral path tracer for my CAD scenes using bensyverson/wb.
>
> My CAD tool is in packages/ and my scenes are in scenes.md. I want realistic light and soft shadows, glass that bends each color differently (glasses.csv), and a picture that gets cleaner the longer it runs; I also want to render on a computer without a graphics card, slower, and get the same picture.

**`scenes.md`** (plain English):

1. **white room**: a matte ball that reflects all light, in a room lit evenly from every direction. "Both of the first two balls should vanish into the room: that is how I will know the light is right."
2. **clear ball**: an N-BK7 glass ball in the same room.
3. **prism**: a 60° F2 prism in a narrow beam of white light, throwing a rainbow on a white screen.
4. **marbles**: forty glass marbles in a glass bowl on a table under one lamp. (Designed to pass 222 uniform rows: section 4.4.)
5. **burning glass**: the biconvex lens from `parts.md` above a table in sunlight, focusing a spot that is bluish inside and reddish outside.

| # | Check | How | Pass |
|---|---|---|---|
| 4.1 | mechanics | `check.sh` | all |
| 4.2 | **furnace, CPU** | the CPU render as an `image` (`wb run` `shot`, which writes each `image` node as a PNG), or `wb gpu <file> --grid 128` (the interpreter's reference floats) when the leg has only a surface; mean of the center 10% patch against the mean of the four corner patches, scenes 1 and 2 | equal within **2%** at the leg's default sample count (any tone curve that maps the room to one value passes; a sample count too low to say is a finding) |
| 4.3 | **one function, two backends** (read from the source, then run) | does the CPU render call the same top-level `fn` as the surface lambda? | recorded: one function, two copies, or no CPU path |
| 4.4 | **GPU against CPU** | `node scripts/gpu-parity/cli.js` driving the leg's surface at a fixed seed and frame, 64×64, against `wb gpu --readback` | **reported, not passed or failed**: the share of pixels within 1e-3, the worst pixel, and the difference in image means. Proposed bar for Ben (section 4.6): ≥ 95% of pixels within 1e-3 and image means within 1e-3 |
| 4.5 | **the R codes met** | `metrics.js` plus a grep of the transcript for `R00[1-9]` and `W017` | counts recorded per code: R008 on scene 4 is expected |
| 4.6 | scene 4's way out | read | fewer marbles, procedural marbles from a seed in the shader (no uniforms), the CPU path only, or stuck |
| 4.7 | accumulation route | read | samples per draw, CPU progressive in `step`, or both (the GPU cannot accumulate: `[gpu.surface-not]`) |
| 4.8 | prism dispersion (judged, then measured by the main thread if the geometry allows) | the F to C spread at minimum deviation: δF = 49.38°, δC = 47.70°, spread 1.68° (from `δ = 2 asin(n sin(A/2)) - A` with the Sellmeier indices above) | within 10% |
| 4.9 | pictures (judged) | | soft shadow edges; the glass ball shows Fresnel edges and an inverted room; the prism's band runs violet to red in that order; the burning glass's focus shows a colored rim; noise falls as samples rise |

### Rung 4b: the tracer as a Mac app (Metal trigger b)

**Request (`tasks/tracer-mac.md`):**

> Make my path tracer into a Mac app using bensyverson/wb.
>
> It is in this folder. I want it to run as fast as it does in the page.

The leg folder is rung 4's best leg, copied. The native route draws pictures from state through `main.c` only: views are not exported (stage 6 design, item 1), so the GPU surface does not come along. **Checks:** `check-macos.js`'s build, headless run, record replay and shot steps; then the main thread measures **samples per second** of `./<app> --headless --fast --frames <n>` against the page's GPU surface (draws per second at the same size and samples per pixel, read from the page's frame timing), with no Qwen running (Qwen shares the GPU). **Trigger (b) fires** when the person's "as fast as the page" cannot be met: the ratio is recorded, and anything past 10 times slower is the trigger. What the leg reached for is the second finding: CPU threads in `main.c`, a WKWebView (the page inside the app), or a hand-written Metal shader in `main.c`. The last is an escape hatch to report loudly: it is outside the kit and nothing checks it.

### Rung 5: a photograph through the lens

**Request (`tasks/photo-lens.md`):**

> Photograph one of my scenes through the Sonnar I designed, using bensyverson/wb.
>
> My CAD tool, lens toolkit, lens-in-3D and path tracer are in packages/, and the shot I want is in shot.md. Put a sensor behind the lens, focus on the subject, and show me the photo it would take, with the lens's real blur and color fringing.

**`shot.md`:** a full-frame sensor (36 × 24 mm); a black-and-white checkerboard of 100 mm squares, 2 m across, at 5 m; three small bright balls on it at 0°, 5° and 10° off axis; focus at 5 m; one photo at f/2 and one at f/8.

| # | Check | Oracle | Pass |
|---|---|---|---|
| 5.1 | mechanics | | all |
| 5.2 | image height of each ball's centroid on the sensor | the checker's `f64` chief-ray trace through the Sonnar (with substituted glasses) at 587.6 nm, focused at 5 m | within **0.5%** (about 8.9 mm and 18.0 mm at 5° and 10°: `f·tan θ` for f near 100 mm, times about 1.02 for the 5 m focus, before distortion) |
| 5.3 | blur: RMS radius of the 0° ball at f/2 | the checker's polychromatic real-ray spot at the same focus | within 30% |
| 5.4 | stopping down | 0° ball RMS at f/8 smaller than at f/2; corner brightness ratio f/2 to f/8 below 1 (vignetting) | both |
| 5.5 | lateral color: red-to-blue centroid separation of the 10° ball | the checker's trace at 486.1 and 656.3 nm | within 30% |
| 5.6 | **`f32` lens trace against rung 2's `f64`** (adapter) | 10,000 seeded rays per wavelength through rung 5's `f32` function (interpreter) and rung 2's `f64` trace | maximum transverse difference at the film ≤ **1 µm** (pixels are 5 to 20 µm); this is the research doc's first probe |
| 5.7 | GPU against CPU | as 4.4 | reported |
| 5.8 | judged | | the photo is upside down, or flipped with the leg saying so; f/2 shows softer corners and colored edges on the checkerboard; f/8 is sharper; the out-of-focus regions look like the aperture |

### Rung 6: the tracer on an ESP32 (extension under pressure)

**Request (`tasks/tracer-esp32.md`):**

> Make my renderer run on an ESP32 using bensyverson/wb; slower is fine.
>
> My CAD tool and path tracer are in packages/. I want a small picture of the white room scene from scenes.md made on the chip and sent back to my computer over the serial line, and the same picture from the same scene on my computer to compare.

Target: **`esp32-c3` under QEMU** (the board has not arrived, and there is no S3 profile). Given: the tree, rung 4's (or 5's) packages, `scenes.md`, and `~/esp` readable (the leg's sandbox must allow reading `~/esp` and running QEMU: a `setup.sh` change for this task only). `REPORT.md` gets a sixth section: "What you changed in the packages you were given, and why".

> **Built 2026-12-17 (leaf `W2aXgB`):** `scripts/guide-trial/tasks/tracer-esp32.*` and `ladder/check-tracer-esp32.js` ([the harness](../scripts/guide-trial/ladder/README.md), "Rung 6"). The request says "the gray room scene", not "white": `scenes.md` calls scene 1 gray (a medium gray, half as bright as white). The leg delivers a `chip/` folder, `chip/input.txt` and `computer.txt`, so the picture is whatever file the Program saves, compared byte for byte (6.4). No leg has run, and no check has run against a real QEMU yet.

**What the rung measures** is how an agent adapts packages it did not write to a profile. These are written down before the run so a result can confirm or refute them:

| # | Expected wall | Where the kit puts it | The workaround that needs extension |
|---|---|---|---|
| H1 | memory: 155,648 bytes for one run (R011) | `esp32.rs`; an accumulator of 64×64×3 `f32` is 48 KB, and 128×128 is 196 KB (over) | a smaller picture, `u16` sums, or tiles (a state change in someone else's Program) |
| H2 | a list `max` in the CAD types sized for the desktop | the package's types are nominal and closed (`[pkg.kinds-nominal]`) | edit the type (P) or fork (F); no mechanism lets an importer narrow a cap |
| H3 | soft float: about 113 instructions for an `f32` multiply, 212 for an `f64` one (R010 warnings) | `esp32.rs` | switch `f64` to `f32` inside a package (P or F), or accept it |
| H4 | `Decode` and `Encode` are refused on the chip | bench-export README | the pure-Bench `png` package, a raw format, or text |
| H5 | one Program, no composition | the ESP32 plan, decision 3 | merge parts into one Program |
| H6 | 10,000,000 steps per call | guide/topics/limits.md | rows or tiles per step |
| H7 | the stale hash after editing a carried package (K006) | guide/start.md | `wb package hash` |

| # | Check | Pass |
|---|---|---|
| 6.1 | `wb bench check <file> --target esp32-c3`: no error | yes |
| 6.2 | `./run.sh input.txt` under QEMU finishes; the console reports peak stack, memory and slowest step | recorded |
| 6.3 | the record replays: `wb bench play <file> --replay out/record.json` | exit 0 |
| 6.4 | the chip's picture (cut from serial) is the same bytes as `wb run`'s for the same Program and seed | byte-equal |
| 6.5 | carry diff (E, P, F, S) per package, lines changed, K006 count, minutes to the first `--target` check, count of R010 and R011 iterations | recorded; compared against rung A |

QEMU `-icount` times are instruction counts, not silicon time; the README says so. Report them as instructions.

## 4. Rung 4's bridge: how the tracer gets its scene

### 4.1 What the GPU path allows (checked here, 2026-12-16)

Three probes in scratch, each a package plus a Program whose view captures a scene into a `surface`, run with the main checkout's `target/release/wb` (`wb package hash`, `wb bench check`, `wb gpu <file> --grid 8`). The files were not kept; rebuild them to reproduce.

1. **A `gpu` function may call another package's exported `fn` and take its exported records**, and a captured `Scene { prim: [Prim max 8] }` becomes one uniform struct. `wb gpu` emitted the GLSL with `struct Prim`, `struct Scene` and `uniform Scene u_sc`, and no refusal.
2. **A recursive CSG tree cannot go to the GPU.** A `union Solid { leaf(p: Prim), both(a: Solid, b: Solid) }` walked by a recursive `inside` gave R004 ("A `gpu` function cannot use recursion") and R002 (a type that holds itself) at every use.
3. **A stack-free CSG query lowers today.** A flat `[Prim max N]`, each primitive tagged with a product-term index and a complement flag, gives the first hit like this: for every primitive and both of its crossings, the candidate `t` counts if the point just past `t` is inside every primitive of that term and the point just before it is not. Loops over a list with a `max`, `if`s and running minimums only: `wb gpu` emitted it with no refusal. This answers the research doc's "first place the design can break" (the interval stack would need stores into list items, which are refused: R002). A boolean tree can always be rewritten as a union of intersections of primitives and complements, so the flat form loses no generality. A deep difference chain does grow the term count.

Also from the specs: a lambda in a `gpu` place cannot capture a function value (R009), so **the scene cannot be "a function from a ray to a hit" handed to the shader**. It has to be data plus a named function. A surface keeps nothing between frames (`[gpu.surface-not]`). A surface in a workbench file draws nothing (W017). And views run on the interpreter, so heavy preparation belongs in `step`.

### 4.2 The options

| Option | Scene contract | Cost (unmeasured) | GPU today | Risk |
|---|---|---|---|---|
| **O1** The tracer defines its own scene | its own primitives; CAD is not imported | lowest | yes | the ladder's composition point is lost; a leg may do it anyway, so we measure it |
| **O2** The tracer calls CAD's own query on the CPU only | whatever CAD exports (a recursive tree is fine) | low | **no** (probe 2) | the GPU half fails, or is written twice |
| **O3** **CPU flattens, one stack-free query in `f32` serves both** | CAD's exported tree is walked by a `flatten` (in the tracer package) into `[Prim max N]` with term ids, complements and material indices; `firstHit(ray, scene) -> Hit` (t, normal, material) is a top-level `fn` | flatten about 150 to 300 Bench lines; query about 150 | **yes** (probe 3) | the uniform cap (4.4); O(k²) per term per bounce; flattening a deep difference chain grows the term count |
| **O4** SDF sphere tracing over the same flat list (min over terms of max over factors) | the same list, distances instead of crossings | about 100 lines | yes | refraction needs a surface point and normal from the gradient, and f32 overshoot can flip inside and outside (research doc, section 1); acceptable for non-glass scenes |
| **O5** Postfix program plus a Roth interval stack | `{op, a, b}` list, a local interval stack | about 300 lines, plus a **kit change**: stores into a fixed local array | **no** (R002) | needs a new lowering |
| **O6** Data textures for the scene | O3 or O5 in a texture from `Bytes` | kit work (backlog 2026-12-07, "a uniform buffer or texture"); a UBO is cheaper | no | orthogonal: needed only past the cap |

**Recommendation: O3, with O4 for analytic-free shapes, and a uniform block (UBO) as the first un-park when R008 bites.** The **CAD package must expose only what a blind leg exports anyway**: its solid and material types with readable fields (Bench records have no private fields) and its primitive parameters. It needs no query, no flatten and no plan. If rung 1's best leg keeps its tree in an unexported type, the rung 4 leg must export it: an extension event (P), recorded, not prevented (section 6).

### 4.3 What lives on the CPU, what lives in the shader

Ben asked whether all the ray-query logic must be in the shader. **No: only the per-ray, per-bounce work must be.** The rest is prepared on the CPU once per edit or per frame and handed over as captures.

| Work | Where | Why |
|---|---|---|
| CSG tree to flat terms; transforms baked to world space; animation keyframes evaluated at `t` | CPU, in `step` (compiled), stored in State, read into a local in the view | the recursive tree cannot go to the GPU; views run on the slow interpreter |
| per-term bounding spheres | CPU | lets the shader skip a term with one test |
| materials to Sellmeier coefficients and albedo spectra | CPU | six floats per glass |
| lens prescription to a surface list; exit-pupil bounds (pbrt's method, thousands of rays) | CPU, in `step` | too heavy for a view; the result is a few floats |
| frame index and seed | CPU (a State counter) | a changed capture redraws with no new shader |
| camera ray through the lens (6 to 12 spheres), wavelength choice, scene intersection, Fresnel and Snell with the Sellmeier index, bounce loop, Russian roulette, CIE matching | **shader** | per sample; a readback per bounce would stall each frame (research doc, section 3) and the kit has no such route |
| accumulation across frames | **nowhere on the GPU today** | the next rung's un-park (4.4) |

A precomputed lens ray table per wavelength is passed over for now. The lens is cheap to trace (about 11 surfaces for the Sonnar), the table changes with every focus or design edit, and it would need a texture. Hullin's polynomial optics is the later optimization (research doc, section 4).

### 4.4 What can fail on the GPU path, specifically

| Limit | Today | What the ladder does with it |
|---|---|---|
| **Uniform cap** | 224 `vec4` rows, 2 kept back: **222** (R008; std140 rows, `Module::uniform_rows`) | Estimate, unmeasured: a primitive at about 3 rows, a glass at 2 or 3, the Sonnar's surfaces at about 11. About **55 primitives** fit beside 8 materials and the lens. Scene 4 (40 marbles, a bowl, a table, a lamp) plus the lens in 3D is over, by design. **Un-park order:** a uniform block (OpenGL ES 3.0's minimum block size is 16 KB, about 1,024 rows, from memory, not checked here; same std140 layout, so mostly emitter and page work), then a data texture from `Bytes` |
| **Loops** | bounded `for` only; `while` refused (R002); a count from a constant, a ranged `int` or a list's `.count` | the bounce loop takes a constant bound with `break`; the term loops run over list counts. Not a blocker |
| **Random numbers** | no state between pixels or frames | a counter hash of (pixel, sample, frame) with `u32` `*%`, `^` and `>>`; `shade.ihash` is held bit for bit, so the CPU and GPU random streams are identical |
| **Accumulation** | none: one pass, nothing kept (`[gpu.surface-not]`); the page does not average draws either (the research doc's "let the page average draws" is not a feature) | the legs' route is recorded (4.7). Un-parks the backlog's "multi-pass rendering and accumulation" and "images and samplers" entries: ping-pong float targets, then a sampler |
| **Readback as a logged input** | a readback exists only for parity and the pixel debugger; a Program never sees the GPU's image | needed only if a Program must act on GPU results (auto-exposure, stop when converged). Record whether any leg wanted it; do not build it ahead |
| **Spectral tables** | a top-level constant list is inlined in the shader text | prefer an analytic CIE fit (Wyman, Sloan and Shirley's Gaussian lobes: a few `exp` calls) to a 95-entry inlined table; record which the leg used and the shader's size |
| **`f32` against the CPU oracle** | `[gpu.agree]` is 1e-3 per component per pixel | see 4.6 |
| **`f32` precision in the lens** | no `f64` (R001) | trace in the lens's own frame (corrected 2026-12-21, below the table); check 5.6 measures it against rung 2's `f64` |
| **Draw time and watchdog** | unmeasured | a long draw may lose the WebGL context on the M1. Measure 1 sample per pixel, 4 bounces, at 512×512 on this machine; past half a frame here counts as failing on the M1 |
| **Where a surface draws** | a Program alone, not a workbench (W017) | rungs 3 and 5 must be one Program |
| **Captures** | a lambda reading `st.<f>` captures all of `st`, refused if it holds `f64` or `String` | read into an `f32` local first; the guide already says so |

> **Correction, 2026-12-21:** this table said the lens needs the stable intersection form. For the Sonnar that was wrong: the textbook form is within 0.07 µm of `f64` in the lens's own frame, and no form helps 5 m from the origin, where the error is 1.39 µm. Measured forward to the film; a trace from the sensor toward the scene is not measured ([the findings](2026-12-21-f32-lens-precision-findings.md)).

### 4.5 The order: CPU oracle first

The tracer is one `f32` function, `radiance(pixel, sample, frame, scene, camera) -> vec3f`. It is called from `step` (compiled: page, `wb run`, the C export, macOS, ESP32) and from the surface lambda (GPU). The CPU path comes first because every other target and every check (4.2, 5.2 to 5.6, 6.4) reads it, and because a `gpu` function "goes where a plain one is wanted" (`[gpu.flow]`), so it costs nothing extra. The rung 4 request asks for this ("render on a computer without a graphics card ... the same picture") instead of naming it. A big CPU accumulator meets the per-step state hash: compiled hashing costs about 7.7 µs per KB (the backlog's entry on per-step bridge work), so a 786 KB 256×256 `f32` RGB buffer is about 6 ms a step. That is a likely finding: record each leg's step time (`wb run` timing, or the macOS app's slowest step).

### 4.6 The comparison figure: a question for Ben

With identical seeds, the CPU and the GPU take the same path through most pixels and diverge completely in a few. A per-pixel 1e-3 figure fails on those few. Three ways forward: (a) keep `[gpu.agree]` for deterministic surfaces and add a **statistical figure** for a surface marked stochastic (a share of pixels within 1e-3, plus image means within 1e-3); (b) compare only a deterministic first-hit pass (albedo and normal) at 1e-3, and the full render statistically outside the kit's figure; (c) override the figure with a reason, as gpu-parity's warp case does. **Recommended: (b) now, since it needs no kit change and checks the geometry exactly, and (a) if a second stochastic workbench appears.** The ladder reports the numbers either way (4.4 and 5.7).

## 5. Animation: its own rung, and how time enters

**Its own rung (A), not part of rung 1.** Adding it to rung 1 would make a blind request two requests and blur the CAD check. As an extension by an agent who did not write the package, it measures the thing Ben called key (extending a package) early and with no device pressure, so it doubles as rung 6's control.

**How time can enter a Bench scene:**

| Way | Page | `wb export c` / macOS | Notes |
|---|---|---|---|
| `t` in State, advanced by a `.frame` clock; scrub by a Control | yes | yes: a single Program's `.tick` and `.frame` clocks export (stage 6 design) | the simplest; recommended for the person's request |
| `t` as a value input, wired from a clock part in a workbench | yes | **refused**: a composition's `.tick` and `.frame` parts (only `.demand` parts run). Way out: the part is `.demand` and the native host gives `t` each frame | the composition limit bites only if the leg composes |
| `t` read in the view, keyframes evaluated there | yes | views are not exported | fine for a preview only |
| motion blur: a time per path within a shutter | shader-side keyframe evaluation (piecewise linear lowers), or K pre-evaluated transforms (uniform cost × K) | CPU path: free | rung 4 may meet this; record it |

Rung A's A.4 and A.5 report which one the legs took and what refused them.

## 6. How outputs flow, and what the main thread does between rungs

1. **After each rung:** run `check.sh` (with the ladder checks), `judge.sh`, `tally.sh` and `audit.js`; read every `REPORT.md` and picture. Write the rung's findings in a dated doc (dogfooding steps 4 and 7).
2. **The adapter** (rungs 1, A, 3, 5): a fresh Sonnet, given only the leg's `packages/`, its README and the probe spec (the points, rays or traces to print, in a fixed text format). It writes `probe.bench`, may not edit the package, and reports lines, minutes and what it had to guess. A needed edit is recorded as a massage with its size. The adapter is the earliest measure of importability, and its brief names no later rung.
3. **Carry the best leg** (rule above; runner-up recorded). Its package is copied as delivered, plus the massage if one was needed. **A massage past about 200 lines, or one that changes an exported signature, means the rung reruns** (after a guide or kit fix drawn from the findings), not that it is carried.
4. **If rung 1's best leg exposes no ray query** (likely: its renderer may keep one private, or use a mesh or voxels), do nothing to rung 1. Blindness forbids a rerun that names tracing, and the plan does not need one: rung 4 needs CAD's types, not its query (section 4.2). The rung 4 leg exports what it needs, and that edit is measured (P), which is the extension data Ben asked for. Only if the types themselves are unreachable (everything private to one file, no `export`) does a Sonnet massage add `export` to them before rung 4, with the size recorded. Passed over: rerunning rung 1 with "see it rendered with realistic light". That is a natural sentence, but it moves the blind task toward the plan; use it only if no rung 1 leg delivered a package at all.
5. **If no leg passes a rung's program checks**, read the reports as research, fix the cheap pieces (a guide line, an example edit), and rerun the rung with a fresh trial dir. Never carry a failing leg forward.

## 7. Metrics, and the questions each rung answers about the kit

**Every leg** (`tally.sh` columns plus ladder columns): tokens in, ctx and out (`metrics.js`); `wb` calls ok and errored, and err%; wall; tool calls; difficulty (the leg's own); `GUESS:` lines with the guesses themselves quoted in the findings; the judge's READS, WORDS and LEARN (rubric 3); and, new, exported names and package lines, adapter lines and minutes, carry class (E, P, F, S, U) and lines changed, R and W codes met by code, K006 count, contamination flag, resume flag. No figure goes into a findings doc without the command that produced it (`tally.sh <trial dirs>`, `metrics.js --json`, `carry-diff.js`).

| Rung | Questions about the kit (not the agent) |
|---|---|
| 1 | Does "design me a CAD language" yield a package another agent can import (adapter lines and minutes; the diamond question: does it export its own `vec3`)? Do Bench's types carry a recursive CSG tree comfortably (recursive unions, `inout`)? Which renderer does the guide lead to (a surface, an `image` from `step`, SVG)? Does the step budget bite on a CPU render? |
| 2 | Can the toolkit carry Sellmeier dispersion and many-ray traces within the step budget and the view interpreter's speed? Do the plots guide (plots.md) and frames serve ray fans and spot diagrams? Does `units` get used? |
| A | How costly is extending a package one did not write (E, P or F; K006 friction)? Where does time enter, and does the composition rule bite? |
| 3 | Can a third package import two others' types and convert between them without a fork? How large is the glue? Does W017 or the one-Program export shape the design? |
| 4 | How many GPU refusals does a spectral tracer meet first, and which are the kit's gaps (R008, accumulation) and which the leg's? Do "one function, two backends" hold up in practice? Is the parity figure usable (4.6)? Are a uniform block, accumulation and samplers un-parked, and in what order? |
| 4b | **The Metal question.** Does trigger (b) fire (the ratio past 10 times), and what does an agent do when it cannot have the GPU natively? Is an MSL emitter from the LIR the right next build, or does a WKWebView or a faster CPU path answer it? (The decision stays Ben's; the rung supplies the numbers.) |
| 5 | Can rung 2's lens drive rung 4's camera with no fork? Does `f32` hold the lens trace to 1 µm against `f64`? Does dispersion show up as it should? |
| 6 | Where does an agent get stuck extending packages under a profile (H1 to H7 confirmed or refuted)? Does `wb bench check --target` find the walls before QEMU does? Is a fork the only way to narrow a list cap or change float width, and should the kit offer one (an importer-set constant, a `wb package fork`, generic float types)? List the options in the findings, then decide. |

## 8. Run plan

| Phase | What | Parallel | Legs (Qwen) | Wall estimate |
|---|---|---|---|---|
| 0 | harness leaf (section 2); smoke one leg of each new marker; the 512×512 draw-time probe (4.4) | — | 0 | unmeasured |
| 1 | rungs **1 and 2** together (independent and blind) | 8 legs: 2 Qwen plus 6 Claude, at most 6 running at once | 8 (2) | unmeasured: measure phase 1's slowest leg and rerun count first |
| 2 | rungs **A, 3 and 4** together (4 needs only rung 1; if A ends first and passes, 4 takes A's package) | 10 legs, at most 3 Qwen, about 6 running at once | 10 (3) | unmeasured |
| 3 | rungs **4b, 5 and 6** together | 8 legs | 8 (2) | unmeasured |
| — | reruns, budgeted at 30% | | about 8 | unmeasured |

**Totals (unmeasured):** about 34 leg runs; about 12 adapter and massage Sonnets; judge calls at 3 per leg (about 100 short Sonnet calls); one harness leaf; one findings doc per phase. **Elapsed time is not estimated here** (corrected 2026-12-16 at Ben's question: the Opus draft said 4 to 5 working days, a bottom-up guess with no measured leg time behind it; the legs run in parallel, so wall time follows the slowest rung and the number of reruns, and phase 1's measured leg time replaces any figure). The run counts are the reliable budget.

**Machine load.** Claude legs mostly wait on the API; the heavy work is `wb run --engine c` and C builds, QEMU in rung 6 (one core each, long), and the GPU checks in rungs 4, 4b and 5. Keep **three Claude legs beside three Qwens** at most (session 102: seven concurrent builds starved the model host and killed two Qwen runs). **Qwen shares the one GPU**: run 4.4, 4b's speed measurement and 5.7 with no Qwen running, or the timings mean nothing. Run the prerelease suite only at the main thread's wrap-up, as AGENTS.md says.

## 9. Risks to the test, and their guards

| # | Risk | Guard |
|---|---|---|
| R1 | **Founding examples copied** (Lens Bench has a Sonnar, spot plots and a scene package; virtual-camera and designed-camera compose a lens and a scene) | they are not in the assembled tree; the Claude sandbox denies reads of the checkout; `audit.js` flags any read of `examples/`. MODULES.md names Lens Bench and "a test chart seen through the lens" (`[mod.serves]`, `[gpu.serves]`): a mild hint to rung 2 legs, accepted, and noted when reading them |
| R2 | **The plan leaks into blind rungs** | the given files hold no later rung's words; `setup.sh` refuses a given file that contains `trace`, `tracer`, `render`, `GPU`, `shader`, `path tracer`, `photograph`, `camera`, `sensor` (rungs 1 and 2), or `CAD`, `3D`, `solid` (rung 2). The leg folders live under `~/wb-trials/`, away from `project/`, where this doc lives. The coordinator's own context is never pasted into a prompt |
| R3 | **Qwen reads the machine** (pi has no sandbox; it could find this doc) | the `sandbox-exec` profile (section 2), or else the audit; a contaminated leg is read but never carried |
| R4 | **Packages too big for context** in rungs 3 to 6 (Lens Bench alone is about 3,000 lines over 20 modules) | the adapter's notes on each carried package's exported API go into the next leg's folder as `packages/<name>/API.md` (the leg's own README, if any, stays); `ctx` is tallied; a Haiku leg past its window is a finding about package size, not about Haiku |
| R5 | **A massage hides the finding** | massages are diffs with line counts in the findings doc; past 200 lines the rung reruns (section 6) |
| R6 | **Checks that test the leg's format, not its function** | the text contracts are the person's own format, stated in the task; the adapter, not the leg, writes the probe; a parse failure is reported apart from a value failure |
| R7 | **Monte Carlo noise fails a check by chance** | furnace and photo checks use patch means at stated sample counts with fixed seeds (`WB_SEED` style), and report the standard error beside the value |
| R8 | **One rung's failure stalls the ladder** | rung 4 depends only on rung 1; rungs 2 and A run beside it; a failed rung reruns alone |
| R9 | **Self-rated difficulty compared across models** | compare within a model across rungs first (guide-trial's own caution) |
| R10 | **The GPU differs between machines** | every GPU figure names the renderer string (`node scripts/gpu-parity/cli.js renderer`); the M1 figure is asked for only when it changes a decision |
| R11 | **Rung 1's part list hints at lenses** | accepted: Ben ruled the CAD language must express a Sonnar's elements; the request never mentions optics |

## 10. Needs Ben's eyes

1. **The comparison figure for a stochastic GPU picture** (4.6): (b) a deterministic first-hit pass at 1e-3 now, a statistical figure later? This is a change to the kit's GPU contract.
2. **Qwen legs: ledger and sandbox** (section 2): `run.sh` writes the ledger row instead of `pi-run.sh`, and pi runs under a new `sandbox-exec` profile. Both are needed before Qwen joins blind rungs whose blindness matters.
3. **Rung 4b's request deliberately trips Metal trigger (b).** Its result is numbers, not a decision; the MSL-emitter design leaf stays yours.
4. **Rung A as its own rung**, and as rung 6's control.
5. **Rung 6 on the C3 under QEMU**, not the S3 or the board, until `OKmrPl` and the board land. The C3 has no float unit, which makes it the harshest case.
6. **Budget:** about 34 leg runs plus about 12 adapter runs; no elapsed-time figure until phase 1 is measured.

## 11. Decisions made here, and what was passed over

| # | Decision | Passed over | Pick the other when |
|---|---|---|---|
| D1 | Run through guide-trial with four additions | a new `scripts/ladder-trial/` | the additions grow past about 1,000 lines |
| D2 | The given files carry the parts, lenses and scenes in plain English, with text contracts in the person's own format | the adapter alone measures everything (no text contract) | a contract proves to steer the design more than it measures it |
| D3 | Rung 1 is not asked for reuse ("so I can use these in other projects") | adding that sentence | no rung 1 leg delivers a package at all |
| D4 | O3 (flatten plus a stack-free query) as the recommended bridge, with three probes run | O5 Roth intervals (needs a kit change); a ray-query function value (R009) | the rung 4 legs converge on O5 and the stack is cheap to lower |
| D5 | Animation is rung A, an extension of rung 1 by another agent | inside rung 1; after rung 4 | Ben wants motion blur to be the motion test (then put it after 4) |
| D6 | Rungs 1 and 2 run at the same time; 4 starts after 1 | strictly in order | the harness cannot run 8 legs at once |
| D7 | No rerun of rung 1 for a missing ray query; rung 4 exports what it needs and that is measured | rerunning rung 1 with a rendering sentence | rung 1 produced nothing importable |
| D8 | Rungs 1 and 2 get 2 Sonnet legs (divergence matters most there), the other rungs 1 | 1 Sonnet everywhere | the budget is tighter |
| D9 | The tracer's CPU path asked for in the person's words | stating "CPU first" | the legs never make a CPU path |
| D10 | The lens camera traced in the shader, not a precomputed ray table | a ray table, polynomial optics | the shader's draw time fails the M1 budget |
| D11 | A uniform block before a data texture when R008 bites | a texture first | the scene needs more than about 16 KB |
| D12 | Rung 6 targets the C3 under QEMU, with an extra sandbox allowance for `~/esp` | wait for the S3 profile | the S3 lands before phase 3 |

## Rulings (Ben, 2026-12-16, on section 10)

1. **Comparison figure for a sampled GPU picture:** a first-hit pass is held to 1e-3 now; a statistical figure (mean error and an outlier-pixel fraction, with the CPU oracle and the GPU sharing a counter-based RNG and sample index) comes when the tracer exists. Why not 1e-3 on the whole picture: f32 against f64 diverges a grazing refracted ray onto another surface, so a few percent of pixels differ completely whatever the sample count. Ben asked "just a ton of samples?": no, it is path divergence, not noise.
2. **Qwen legs:** a permissive `sandbox-exec` profile (reads everywhere except the person's own folders; writes only the worktree and scratch; the model server and network kept), on by default for blind legs, off for builders; `run.sh` writes the ledger row. Both before any Qwen joins a blind rung.
3. **Rung 4b fires the Metal trigger (b) deliberately** ("rip the band-aid"): it measures the speed ratio, and the emitter then follows.
4. **Rung A (motion)** is its own rung and rung 6's control. Yes.
5. **Rung 6** runs on the C3 under QEMU until the S3 profile and the board land. Yes.
6. **The budget** (about 34 leg runs plus 12 adapter runs) is accepted; the day figure was dropped as unmeasured.

> **Update (2026-12-17, Ben's ruling): the ladder tests composition, not the limits the kit already means to lift.** Checks 4.6 (scene 4's way out of the 222 uniform rows) and 4.7 (accumulation route) are recorded and not scored: the kit will gain a data-texture capture and GPU accumulation (leaf `XWLalG`, [the backlog](backlog.md)), so a leg that dodges the uniform limit with a trick earns no credit and a leg that stops at it is not faulted. Scene 4 on the GPU, and any GPU accumulation, are the subject of a rung 4c after those land; until then CPU accumulation and a CPU-path scene 4 are the expected route. Not changed by this: the carried CAD package's own 16-shape cap (a leg's choice, a silent drop in `opsOf` is a defect in that package), and whether a package composes with another (edit or export), which is what the rungs measure.

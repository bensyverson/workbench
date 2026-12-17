# ladder

The harness for [the ambition ladder](../../../project/2026-12-16-ambition-ladder-test-design.md)'s blind rungs (phase 0, leaf `8ApU7A`): rung 1 (`tasks/cad.md`, a CAD language), rung 2 (`tasks/lens.md`, a lens toolkit) and rung A (`tasks/motion.md`, motion added to rung 1's package: leaf `75n6X3`). It rides on [guide-trial](../README.md): `setup.sh`, `run.sh`, `check.sh` and `tally.sh` do the legs, and these files add what the ladder needs. No model runs here; every oracle is a program with its own tests (`test/ladder.test.js`), and the end-to-end smoke is `prerelease/ladder.prerelease.js`.

| File | What |
|---|---|
| `cad-oracle.js`, `lens-oracle.js`, `glass.js`, `motion-oracle.js` | the oracles in `f64`: the eight CAD parts as exact solids (membership, nearest-surface distance, ray crossings, volume, mass); a paraxial y-nu trace and an exact-ray trace through spherical surfaces; the Sellmeier index of `tasks/lens.files/glasses.csv`; rung A's time law (the block's smoothstep slide, the ball's circle) and the eight probe points of each of four times |
| `check-cad.js`, `check-lens.js`, `check-motion.js` | the rung's checks, run by `check.sh` when `tasks/<task>.ladder` names the rung: print `PASS`, `FAIL` (steps) and `NOTE` (findings) lines |
| `probe-spec.js`, `motion-spec.js`, `adapter.sh` | the adapter: its spec and prompt (rung 1's seeded stream and comparison in `probe-spec.js`; rung A's four-moment probe and comparison in `motion-spec.js`), `prepare` and `collect` for both rungs |
| `leak.js` | the forbidden words per rung; `setup.sh` refuses a task whose request or given files hold one |
| `audit.js` | the leak audit of a finished leg |
| `carry-diff.js` | the carry-forward diff (E, P, F, S, U) and the manifest `setup.sh` writes |
| `derive.js` | re-derives every number below from the formulas |
| `check-tracer.js`, `tracer-oracle.js` | rung 4's checks (4.2 to 4.9) and the prism's minimum deviation from a glass's Sellmeier index; `smoke/tracer/furnace.bench` is its smoke Program |
| `lens3d-oracle.js`, `probe-lens3d.js`, `check-lens3d.js` | rung 3 (`tasks/lens3d.md`): each lens as glass elements from its prescription (membership, the seeded points, element volumes); its adapter spec, prompt and comparison; its checks 3.1 to 3.7 |

| `motion-oracle.js`, `motion-spec.js`, `check-motion.js` | rung A (`tasks/motion.md`): the time law (smoothstep slide, the circle), the adapter's spec and prompt, checks A.1 to A.5 |
| `smoke/cad/`, `smoke/lens/`, `smoke/lens3d/`, `smoke/motion/` | the hand-written reference solutions (small packages and a Program each) the checks must pass; `smoke/cad/probe.bench`, `smoke/lens3d/probe.bench` and `smoke/motion/probe.bench` are the adapter's stand-ins. Rung A's smoke holds only its `motion` package and scene: its `cad` is `smoke/cad`'s, handed over as setup carries it |

## Running a rung

    scripts/guide-trial/setup.sh cad sonnet          # the leg folder, parts.md in it
    scripts/guide-trial/run.sh cad sonnet            # a Qwen leg runs under the blind-strict sandbox profile (the default)
    scripts/guide-trial/check.sh <leg>               # the guide-trial steps, then ladder/check-cad.js: 1.2, 1.5, 1.6 now
    scripts/guide-trial/ladder/adapter.sh run <leg>       # prepare, the adapter (a fresh Sonnet under the leg's sandbox settings, ADAPTER_TIMEOUT s, default 1800), then collect
    scripts/guide-trial/ladder/adapter.sh prepare <leg>   # (by hand: makes <leg>.run/adapter/ and prints the command that runs the adapter) then `collect <leg>`: plays probe.bench, writes probe.out
    scripts/guide-trial/check.sh --recheck <leg>     # now 1.3 and 1.4 too
    node scripts/guide-trial/ladder/audit.js <leg>   # CLEAN or CONTAMINATED; tally.sh marks a contaminated leg with a !
    node scripts/guide-trial/ladder/carry-diff.js <leg>   # for a leg that was handed packages (tasks/<task>.carry)

**Rung A** (`tasks/motion.md`, with `tasks/motion.files/motion.md`) is run the same way and needs the earlier package first: `tasks/motion.carry` names it, one path per line, absolute or relative to the trial folder (`~` is not expanded), by default rung 1's best leg from the first run, `../2026-12-17-r1a/cad-sonnet/packages/cad`. To carry the runner-up instead, change that line to `../2026-12-17-r1a/cad-haiku/packages/cad` (or run `setup.sh` from a copy of the harness whose `motion.carry` says so); `carried.json` records which. Then `setup.sh motion sonnet`, `run.sh`, `check.sh`, `adapter.sh run <leg>`, `check.sh --recheck <leg>` and `carry-diff.js <leg>` as above. The adapter reads `motion.md` and the leg's `packages/`, and is told to find how the packages expose a part at a time t.

Rung 2 has no adapter: its text is the whole contract. A rung-1 leg with no `packages/` cannot be probed: a massage (a Sonnet writes a package around its one file) comes first, and its size is recorded.

## The checks

| # | Check | Pass |
|---|---|---|
| 1.2 | each part's text line `<name>: <volume> mm3, <mass> g` (any text before the colon; thousands commas read; `mm3`, `mm^3` or `mm³`), the doublet as one line or one per glass | volume and mass within 1%; the log says whether the method was exact (worst volume error under 0.01%) |
| 1.3 | the adapter's `points <key> <bits>` lines: 20,000 seeded points per part in its padded box | at most 0.05% mismatches among points 0.01 mm or more from every surface |
| 1.4 | the adapter's `rays <key> <t> ...` lines (1,000 rays per part), or `none` | within 1e-6 mm; `none` is a NOTE, not a failure |
| 1.5 | mass over volume per part (the doublet's total: the mean of its two glasses) | the material's density within 1% |
| 1.6 / 2.5 | `shot.png` has at least 8 distinct colors | a blank page fails; whether it is a good picture is the judge's |
| A.1 | the page's own steps (`check.sh`), and `shot.png` has at least 8 distinct colors | all pass; a blank page fails |
| A.2 | the adapter's `motion <t> <bits>` lines, t = 0, 0.5, 1, 2 s: for each time eight yes-or-no answers (the ball at its predicted center, 1 mm inside and 1 mm outside its skin; the drilled block's wall 0.05 mm inside and outside each z face, and the hole's axis at its middle) | every answer equals the oracle's (the block's faces within 0.05 mm, so within 0.1 mm of smoothstep; the ball on its circle). At t = 2 s a scene that has already looped to its start is accepted, with a NOTE. `missing motion` (the package cannot give a part at a time) fails |
| A.3 | the carried package (`carry-diff.js`: E, P, F, S, U, with changed lines and K006 findings) | NOTE only: P and F are findings |
| A.4 | how time enters, from a scan of the source: a clock (`.frame`, `.tick`), or a builder's `t`/`time` field | NOTE only; read the source, the scan is a heuristic |
| A.5 | `wb export c --platform macos --program <p>` of each Program (at most six) | NOTE only: `wrote N files`, or `refused:` and the first line of the message |
| 2.2 | `<lens> <nm> nm: focal <f> mm, back <b> mm` for three lenses at 486.1, 587.6, 656.3 | within 0.05% of the paraxial trace |
| 2.3 | the singlet's and doublet's back focal distance at 486.1 minus 656.3 | each within 0.01 mm of the trace; the doublet's at least 5 times smaller |
| 2.4 | `thick singlet spot: <r> um` | within 5% of the trace over a uniform pupil or over 19 hexapolar rings |

| 3.2 | the adapter's `axial <lens> <label>...` line: a point at each surface vertex plus and minus 0.05 mm and at the middle of each element and each gap, from the cumulative thicknesses; a label is `<element>:<glass>` or `air` | every label the oracle's, for all three lenses |
| 3.3 | the adapter's `points <lens> <digits>` line: 5,000 seeded points per lens, each within one element's smaller clear aperture, z over the element's range plus 0.3 mm each way; a digit is the element or 0 for air | at most 0.05% mismatches among points 0.01 mm or more from a surface (a point inside an element's surfaces but past its smaller clear radius is not asked: the edge rule decides) |
| 3.4 | the adapter's `volume <lens> <element> <mm3>` lines | within 1% of the oracle's, the glass ending at the smaller clear radius or at the larger (the leg's edge rule; the check names the one that fit) |
| 3.5, 3.6, 3.7 | the carry diff, the one-Program rule (the Program count and any W017), the judge's overlay of the Sonnar's 3D view and cut on rung 2's cross-section | NOTEs: recorded, not passed |

A part's text is read from each Program of the file with `wb bench play <file> --program <name>` (a file's Programs are listed by `wb bench play <file>`); when that finds none of the expected text, the page's own `text` rows are read (`wb run <file>`, then `print`, which opens the first Program only). Rung 3's smoke leg (`smoke/lens3d/`, a small package, the three lenses and the adapter's stand-in probe) and its wrong variants (two glasses swapped, one wrong, a surface shifted) are `prerelease/ladder-lens3d.prerelease.js`; the unit tests are `test/ladder-lens3d.test.js`. A run of every check against the hand-written smoke legs, and against legs made wrong, is `node --test scripts/guide-trial/prerelease/ladder.prerelease.js`.

## Rung 3: the lens in 3D (phase 2, leaf `Rua5Pb`)

`tasks/lens3d.md` is half-blind: `tasks/lens3d.carry` hands the leg two earlier packages, and `lens3d.files/` is rung 2's `lenses.md` and `glasses.csv`, as written (a test keeps them equal). Its leak list (`leak.js`, `lens3d`) holds back only the later rungs: tracing, graphics, camera, sensor, chip and ladder words; CAD, 3D, solid, glass and lens are the task's own.

**The carry, and why (rule: design section 6 item 3; phase 1 findings).** CAD: r1a Sonnet's `packages/cad`, the smallest adapter (102 lines, about 15 min) of the three legs that passed all nine steps; Haiku (124 lines) is the runner-up. Lens: r2a Sonnet's `packages/lens` (two modules, 767 lines). All four rung 2 legs that finished pass 9/9 and need no adapter, so the rule falls to the pictures and the judge's LEARN: r2a Sonnet and r2a Haiku tie at READS 5, LEARN 5; Sonnet's 8 minutes beat Haiku's 11, and r2b Sonnet (LEARN 4) and Qwen (the rough chroma pane) trail. The main thread reads the pictures and may swap the line in `lens3d.carry` (the runner-up is `2026-12-17-r2a/lens-haiku/packages/lens`). The paths are absolute: a relative one is read under the new trial dir.

**READMEs and the Sonnar file.** Neither carried package has a README (the legs wrote none, and the leg folders hold only `REPORT.md`), and the Sonnar prescription lives in each rung 2 leg's own `lenses.bench`, not in its package. So the rung 3 leg gets `lenses.md` and writes its own lenses; if the carried APIs are too much for its context (design R4), the main thread has a Sonnet write `packages/<name>/API.md`, sized as a massage.

**The adapter.** `adapter.sh run <leg>` works for a `lens3d` leg too: its folder holds `packages/`, the leg's top-level `.bench` files, `lenses.md`, `glasses.csv`, `README.md` if any and the assembled guide, never `REPORT.md`; the spec and prompt are `probe-lens3d.js`'s. The probe builds each lens from the leg's code (a lens is `thick-singlet`, `cemented-doublet`, `sonnar`; an element is one glass body, a doublet's two glasses being two elements, numbered from the front) and prints `axial`, `points` and `volume` lines. A lens it cannot build prints `missing <lens>`, which fails its checks as `missing`, apart from a wrong answer.

**Oracle.** A surface's z at height h is its vertex plus `r - sign(r) sqrt(r^2 - h^2)`; a point is in an element when it lies between the two surfaces and within the smaller of their clear radii; between those radii and the larger it is undefined (the edge rule is the leg's, recorded by the volume check), and the check never asks. `node scripts/guide-trial/ladder/probe-lens3d.js spec` prints the spec the adapter reads, including every axial z and each element's radius and z range.

Rung A's frame (so the oracle and the person's file agree): the block's middle starts at the origin, its hole along z, and slides toward +z by 30 smoothstep(t / 2) mm; the ball's middle is on the circle of radius 25 in the plane z = 0, at 25 (cos pi t, sin pi t, 0). The probe's points are in `adapter/probe-spec.md` (made by `node scripts/guide-trial/ladder/motion-spec.js spec`).

## The numbers, and the command that gives each

Every figure is `node scripts/guide-trial/ladder/derive.js` (a few seconds); its output is the table below.

| Part | Formula | Volume mm3 | Mass g |
|---|---|---|---|
| ball, 20 across | 4/3 pi r^3 | 4188.790 | 32.882 (steel 7.85) |
| drilled block | 20^3 - pi 4^2 20 | 6994.690 | 18.886 (aluminum 2.70) |
| two balls, centers 10 apart | 2 V - lens | 7068.583 | 55.488 |
| overlap | pi (4r + d)(2r - d)^2 / 12, r = 10, d = 10 | 1308.997 | 10.276 |
| tri-rod, rods 10 across | 8 (2 - sqrt 2) r^3, r = 5 | 585.786 | 4.598 |
| biconvex lens | Simpson over the aperture of the thickness, times 2 pi h, 20,000 panels; the surface is `z = vertex + R - sign(R) sqrt(R^2 - h^2)`; cross-checked by cylinder plus two caps (about 2169.2 by hand) | 2170.070 | 5.447 (N-BK7 2.51) |
| meniscus lens | the same | 1121.288 | 2.814 |
| cemented doublet | the same, per glass | 2077.385 + 1882.936 | 5.214 + 6.797 (F2 3.61) |

The design's table is reproduced to the last digit. The lens table is too: thick singlet EFL and BFL 48.6936 and 47.0228 at 486.1327 nm, 49.2130 and 47.5362 at 587.5618, 49.4474 and 47.7679 at 656.2725; doublet 99.4288 and 93.1526, 99.4416 and 93.1819, 99.5151 and 93.2601. The thin lens gives 48.3746. The Sonnar with the substituted glasses: EFL 97.9490, 98.3386 and 98.5676 mm, BFL 46.6658, 47.0113 and 47.2141.

**Where the design's figures were wrong or missing** (also corrected in the design, in place): the "-0.754" and "-0.086" mm shifts are focal-length differences; the back focal distance shifts are -0.7451 and -0.1075 mm (a ratio of 6.9). No RMS spot figure was given: the trace gives 76.61 um (uniform pupil) and 82.71 um (19 hexapolar rings; 88.00 for 10 rings and 95.11 for 6).

**Glasses.** `tasks/lens.files/glasses.csv` holds ten sets: the six Sellmeier coefficients (wavelength in micrometers), the density in g/cm3 and the six-digit glass code. All ten rows were replaced on 2026-12-17 with the values in the refractiveindex.info database (CC0, public domain; retrieved 2026-12-17, its `specs/schott/optical` records, which carry the coefficients, `glass_code` and `density`); the values were cross-checked against the manufacturer's published nd, Vd and code (not copied). The glass names (N-BK7, F2, N-SK16, N-BAF10, N-SF8, N-SK11, N-FK5, N-LAK9, SF2, N-SF5) are Schott's product designations, used only to identify the glass. The coefficients of the eight that were first written from memory all matched; the changes were N-SF8's code (689312 to 689313), N-SF5's (673322 to 673323), and the densities of N-BAF10 (3.76 to 3.745), N-SF8 (2.90 to 2.904) and N-SF5 (2.86 to 2.858). Every row reproduces its code from its coefficients (`derive.js`) except SF2, whose Vd of 33.85 sits on the rounding edge (the code says 648339, the float comes out 648338). N-SF8's Vd is 31.31, in agreement with its code (the test's old "catalog 31.18" was wrong). Neither rung reads the densities (rung 1 carries its own in `parts.md`).

## The seeded stream

Both sides draw from Park-Miller: `x = 16807 x mod (2^31 - 1)` in `f64` (exact: 16807 x stays under 2^53), `u = x / (2^31 - 1)`; points start at `x = 12345` and rays at `4242`, for each part. The probe spec says so in these words, so a Bench probe writes `(16807.0 * x) % 2147483647.0`; the test `the seeded stream is Park-Miller in exact f64` ties the JavaScript to the same recurrence. Each part's box is its bounding box padded by 10% about its center (the meniscus's reaches past its vertex: 5.08 at the back).

## Rung 4: the tracer (half-blind)

`tasks/tracer.md` is the design's request; `tasks/tracer.files/` holds `scenes.md` (the five scenes in plain English), `glasses.csv` (a copy of the lens task's: a test holds them equal) and `parts.md` (a copy of the CAD task's, because scene 5 names its biconvex lens). `tasks/tracer.ladder` says `tracer`; the leak list (`leak.js`) forbids the words of the later rungs (rung, ladder, chip, ESP32, QEMU, microcontroller, Mac app, macOS, Metal, photograph, sensor) and allows trace, render, GPU, shader, glass and lens. `tasks/tracer.carry` carries r1a's Sonnet `packages/cad` (path relative to the trial dir: `../2026-12-17-r1a/cad-sonnet/packages/cad`); **the Haiku runner-up is the commented line below it**: swap the two lines, or pass the other path. `setup.sh` skips `#` lines of a `.carry` file. `carry-diff.js <leg>` then sorts the CAD package into E, P, F, S or U.

`check.sh` runs `check-tracer.js` (4.1 is `check.sh`'s own steps). It needs no GPU.

| # | What the program does | Result |
|---|---|---|
| 4.2 | runs the leg's file under `wb run --out <leg>.run/render` with `shot` at T=0, then `wait for=10`, then `shot` again, and reads the late shot's `image` nodes (any `<leg>/renders/*.png` joins them); a leg with no image is read from `wb gpu --grid 128 --json` (the interpreter's reference floats); scene 1 is the image named like `white` or `room`, scene 2 like `clear`, `glass` or `ball`, else the first two in name order. The center patch (a square of 10% of the shorter side) against the mean of the four corner patches | PASS within 2%; the standard error of the center is printed. A black picture fails; a flat white one passes (whether it is a picture is the judge's). One image only is a NOTE (the check cannot switch scenes) |
| 4.3 | static read of the leg's `.bench` files: the functions the `surface` lambdas reach, against the functions the leg's own hooks (not a carried package's) and non-surface code reach | NOTE: one function (the shared names), two copies, no CPU path, or no surface |
| 4.4 | `wb gpu --grid 8` (does the surface lower; R008 and the rest) and the exact command the main thread runs with the Mac's GPU: `gpuCommand(entry)`, a `node -e` over `scripts/gpu-parity/lib.js` (`runCases`) at 64 pixels | NOTE; the share within 1e-3, the worst pixel and the image means are reported by hand |
| 4.5 | counts `R001` to `R009` and `W017` in the transcript's tool output (Claude, OpenCode and pi events; the leg's own words and tool inputs are not counted) | NOTE |
| 4.6, 4.7, 4.9 | judge prompts | NOTE |
| 4.8 | the prism's numbers: `prismDeviations(F2, 60)` | NOTE: F 49.38, C 47.71, spread 1.67 degrees |

`derive.js` prints the prism: `delta = 2 asin(n sin(A/2)) - A` with the Sellmeier index of F2 at 486.1327 and 656.2725 nm gives 49.381 and 47.708 degrees, a spread of 1.673. The design's 49.38, 47.70 and 1.68 are these rounded (a 0.4% difference in the spread, under the 10% bar). `smoke/tracer/furnace.bench` is a Program with an `image` (the CPU render, pixel by pixel) and a `surface`, both calling one function (`radiance`); a ball that keeps 30% of the room's light (`param(0.3,`) fails 4.2. Tests: `test/tracer.test.js`.

## Traps

- **A motion leg is refused with `carried package ... does not exist`** → `tasks/motion.carry` is read relative to the trial folder (its parent's sibling `2026-12-17-r1a/` must exist) and `~` is not expanded; use a relative or absolute path. (confirmed 2026-12-17)
- **The audit's own-words list shows `lens` and `glass` in a motion leg** → the carried CAD package holds rung 1's lens shapes; the motion leak list scans only the request and the given files, so that is information, not contamination. (confirmed 2026-12-17)
- **Only the first part of a leg's text is found** → `wb run` opens only a file's first Program; read the others with `wb bench play <file> --program <name>`. (confirmed 2026-12-17)
- **A builder field called `name` is refused (A063)** → every builder value already has `name`, the Program's; call it `title`. (confirmed 2026-12-17)
- **The adapter's probe says `its language declares no views` (WB022) under `wb run`** → a Program with no `ui` cannot be opened by the page; the probe is played with `wb bench play probe.bench --program <name>`. (confirmed 2026-12-17)
- **The audit reports `ladder` or `rung` in a leg's own words** → those are the leak list's words, found in the leg's own tool inputs (a scratch folder named `...ladder...` does it); the leg folders live in `~/wb-trials/`, whose names hold neither. (confirmed 2026-12-17)

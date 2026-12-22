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
| `check-tracer-gpu.js`, `accum.js`, `gpu-tracer.js` | rung 4c (`tasks/tracer-gpu.md`): rung 4's request with the GPU half scored; `gpu-tracer.js` is the main thread's GPU commands; `smoke/tracer/accum.bench` is its smoke Program |
| `scenes-gpu.js` | draws any accumulating scene of a leg on the GPU as a PNG, in seconds, with no CPU reference: the pictures to judge by eye (4.6, 4.8, 4.9) |
| `check-tracer-esp32.js` | rung 6 (`tasks/tracer-esp32.md`): checks 6.1 to 6.5 on a leg's chip folder (below) |
| `lens3d-oracle.js`, `probe-lens3d.js`, `check-lens3d.js` | rung 3 (`tasks/lens3d.md`): each lens as glass elements from its prescription (membership, the seeded points, element volumes); its adapter spec, prompt and comparison; its checks 3.1 to 3.7 |

| `motion-oracle.js`, `motion-spec.js`, `check-motion.js` | rung A (`tasks/motion.md`): the time law (smoothstep slide, the circle), the adapter's spec and prompt, checks A.1 to A.5 |
| `check-tracer-mac.js` | rung 4b (`tasks/tracer-mac.md`): the Mac app's build, headless run, shot and record replay, and two findings (the speed command, what the leg reached for) |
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

## Rung 4b: the tracer as a Mac app (Metal trigger b)

`tasks/tracer-mac.md` is the design's request, with the clause "(I did not write it, but it is mine to change)" and no Metal, thread, web view or GPU word (`leak.js`, rung `tracer-mac`). `tasks/tracer-mac.ladder` says `tracer-mac`; **there is no `tracer-mac.native` marker**: that marker has `setup.sh` export a folder from a repo Bench file with the source hidden and the guide left out, which would do the leg's whole job for it, so the leg gets the guide (`LEG-NOTE-ladder-mac.md`) and runs `wb export c --platform macos` itself. `lib.sh`'s `is_macapp` is the one test of it; `setup.sh` writes `deliverable.txt` as `macapp`, and `check.sh` takes that leg through REPORT.md and `check-tracer-mac.js` instead of the page steps.

**The carry.** `tasks/tracer-mac.carry` copies rung 4's best leg: the Opus ceiling-probe leg of `../2026-12-17-r4d/tracer-opus` (`WB_CEILING_PROBE`), with Sonnet's r4b leg as the runner-up (the file's comment says to repoint every line). Carrying only `packages/` would leave out the scenes and render files the tracer is used by, so a carry line that names a **file** is copied to the leg's root as it is (the smallest change: three lines in `setup.sh`); a line that names a folder is a package as before, with its hashes in `carried.json` for `carry-diff.js`. The leg's own `REPORT.md` and `page.html` are not carried.

| # | What the program does | Result |
|---|---|---|
| 4b.1 | `main.c` exists (the shallowest outside `wb/`, `bin/`, `packages/`); the README's printed `cc` line passes `-Wall -Wextra -Werror` and builds it | all pass |
| 4b.2 | `<app> --headless --fast --record r.json --shot s.png --frames 4`: exit 0, a shot with at least 8 colors (the picture is the judge's, `<leg>.run/macapp.png`) | all pass |
| 4b.3 | the record replays on `tree` and `c` against the leg's Bench file that holds the Program | both pass |
| 4b.4 | **the speed (the main thread's)**: samples per second of `cd <app folder> && ./<app> --headless --fast --frames <n>` against the page's GPU surface at the same size and samples per pixel (draws per second from the page's frame timing). **No Qwen may run during the timing** (it shares the GPU). More than 10 times slower fires Metal trigger (b); the ratio is recorded | NOTE with the exact command |
| 4b.5 | **what the leg reached for**, from a scan of `main.c` and any `.m`, `.mm` or `.metal` file: CPU threads, a web view, or a hand-written Metal shader or device | NOTE; a Metal source is printed as `ESCAPE HATCH` (outside the kit, nothing checks it) |

Tests: `test/ladder-tracer-mac.test.js` (the app is a tiny C program built by the machine's `cc`; no window opens, no model runs). Not run by any test: a real leg, the real timing, and a replay by the real `wb`.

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

## Rung 4c: the same tracer, once the guide teaches accumulation

`tasks/tracer-gpu.md` is rung 4's request **word for word**, with the same files (`tracer-gpu.files/`) and carry (`test/tracer-gpu.test.js` holds all three equal); the legs are not told the recipe, which is in `guide/topics/gpu.md`. Its leak list is rung 4's. [The design](../../../project/2026-12-18-gpu-textures-and-accumulation-design.md), section 10. Rungs 4 and 4b are judged as before.

    WB_TRIAL_DIR=$HOME/wb-trials/<date>-r4c scripts/guide-trial/setup.sh tracer-gpu sonnet    # a sibling of 2026-12-17-r1a, or the carry fails
    WB_TRIAL_DIR=... scripts/guide-trial/run.sh tracer-gpu sonnet                              # and `haiku`
    scripts/guide-trial/check.sh <leg>                                                          # 4.7 fails until the readback exists
    node scripts/guide-trial/ladder/gpu-tracer.js readback <leg>                                # sandbox off; about a minute
    node scripts/guide-trial/ladder/gpu-tracer.js speed <leg> --samples-per-step <n>            # or --cpu-cmd '<cmd>' --cpu-samples <n>
    scripts/guide-trial/check.sh --recheck <leg>

| # | What `check-tracer-gpu.js` does | Verdict |
|---|---|---|
| 4.2, 4.3, 4.5, 4.8, 4.9 | rung 4's, 4.3 reading `accumulate` and `accumulateShown` calls as the GPU side | as rung 4 |
| 4.4 | prints the figures `gpu-tracer.js readback` measured: the accumulating surface against `wb gpu --passes <n>`, at its own `passes` or 64, the smaller, at 64x64, or on fewer pixels and passes when the interpreter would take over 4 minutes (the note says which): share of pixels within 1e-3, worst pixel, difference of image means | NOTE: reported, the bar is Ben's |
| 4.6 | scene 4's surface lowers, was read back and is not flat or clipped, and **holds 40 marbles by a person's count** | PASS or FAIL; NOTE "pending" until counted |
| 4.7 | a surface that accumulates (`wb gpu` says so; no source reading) sums at least 2 passes, reads its pass index, lowers, and has a readback made with this shader that is finite and not all white or black | PASS or FAIL (no readback yet is a FAIL) |
| 4.10 | `gpu-speed.json`: passes a second at 256x256 against the CPU route's samples a second (`--engine c` steps, or a command) | NOTE: recorded |

**Names are the leg's.** Surfaces are found by asking `wb gpu` for every Program and surface of the files the page is built from, in the state the page opens in. What cannot be found is declared by the main thread in `<leg>.run/tracer-gpu.json` (all optional): `{"accumulate": {"file", "program", "surface", "set"}, "scene4": {...}, "marbles": 40}`. Scene 4 defaults to the one Program whose name holds "marble". A surface drawn only after a control changes state is out of reach of `wb gpu` (a param can be set with `set`, a state field cannot): 4.7 is then left pending.

**Why the count is a person's.** Legs have held the forty as a list capture, a `copies(at: [...])` chain, a count inside a CAD part and a loop from a seed, so no program counts them for all. The readback records the list lengths the scene's shader reads, and `gpu-scene4.png` is the picture.

## Rung 6: the tracer on an ESP32 (phase 3, leaf `W2aXgB`)

`tasks/tracer-esp32.md` is the design's request ("Make my renderer run on an ESP32 ... slower is fine"), with **the packages handed over**: `tasks/tracer-esp32.carry` carries r4d's Opus leg's `cad` and `tracer` (`../2026-12-17-r4d/tracer-opus/packages/`, relative to the trial dir); `tasks/tracer-esp32.files/scenes.md` holds only the gray room (scene 1 of rung 4's `scenes.md`, and its "ball should vanish" line cut to one ball: the design's "white room" is this scene, which `scenes.md` calls gray; the check's furnace is the same). The target is `esp32-c3` under QEMU: the leg meets it through the guide (`guide/topics/native.md`, "On an ESP32-C3"); the request names neither the target nor QEMU. The leak list (`tracer-esp32`) holds back only the later rungs.

**The leg's deliverable** (`LEG-NOTE-esp32.md`, which `setup.sh` selects with `is_esp32` in `lib.sh`; `<leg>.run/deliverable.txt` is `esp32`): its Bench source and packages, `chip/` (the folder `wb export c --platform esp32-c3` writes, with the leg's `main.c`, and `chip/input.txt`, the lines `./run.sh` sends), `computer.txt` (the commands `wb run <file> --out <folder>` reads to make the same picture on the computer) and `REPORT.md` with a sixth section, "What you changed in the packages you were given, and why". The picture comes back as a file the Program saves (`save` is the only way out of the chip: `out/saved/<name>`).

**The sandbox relaxation (Ben, 2026-12-17; this task only).** A Claude leg's `settings.json` (`setup.sh`) adds `~/esp` to `allowRead` and `Read`, `Glob` and `Grep` of `~/esp/**` to the allowed file tools, so the leg can run `./run.sh` (ESP-IDF and `qemu-system-riscv32` live in `~/esp`, on no `PATH`; `run.sh` finds them there itself). Writes stay in the leg folder, the home folder and the checkout stay denied otherwise, and there is still no network. Why: the whole rung is whether an agent can bring a program it did not write to the chip; without QEMU it cannot see the result. **Every other task's `settings.json` is byte for byte what it was**: the new text is two shell fragments that are empty for any other task, and `test/ladder-esp32.test.js` compares five tasks' files with the old template. A Qwen leg's `sandbox-exec` profile (`blind-strict`) already allows reading `~/esp` and writes only the leg folder; nothing was changed there. `audit.js` does not count `~/esp` as a path outside the leg for this rung (and counts the rest of the home folder as before).

`check.sh` runs only `REPORT.md` and `ladder/check-tracer-esp32.js` for such a leg (no page steps). The check runs the leg's `chip/` in a copy under `<leg>.run/chip-run/` (`./run.sh input.txt --out ... --timeout 900`; the leg's folder gets no `build/` or `out/`), and the computer's picture under `<leg>.run/host-saved/`.

| # | What the program does | Result |
|---|---|---|
| 6.1 | `wb bench check <file> --target esp32-c3` | PASS on exit 0; NOTE: the R010 and R011 counts in its output |
| 6.2 | `./run.sh input.txt` under QEMU | PASS on exit 0 (the run reached `end`); `run.sh` exit 5 (no ESP-IDF or QEMU here) is `pending`, not a fail; NOTE: the slowest step, peak stack and memory from the console's `=== report` line |
| 6.3 | `wb bench play <file> --program <p> --replay out/record.json` | PASS on exit 0 |
| 6.4 | every file the chip saved (`out/saved/`) against the file of that name `wb run <file> --out < computer.txt` saved | PASS when all are byte-equal and the chip saved at least one; the FAIL says the first differing byte. NOTE: the furnace statistic of a PNG or binary PPM (the ball against the room's corners, as 4.2), or that it is not a picture the check reads |
| 6.5 | the sixth REPORT.md section (PASS or FAIL); then NOTEs: the carry diff per package (E, P, F, S, U, lines changed), the K006 count, minutes to the first `--target` command in the transcript, and the transcript's tool outputs holding R010 and R011 (each output is one pass of check, read, change) | recorded; read against rung A's A.3 rows for the same CAD package |

**QEMU times are instructions, not time.** Under `-icount shift=0` QEMU retires one instruction per virtual nanosecond, so the console's `slowest_step_us` (virtual microseconds) times 1,000 is the instruction count ([the spike](../../esp32-spike/README.md): "What it measures"); the C3 on a board takes more cycles for a load, a taken branch or a multiply. Every time this check prints is `instructions`, never seconds.

**What a program cannot decide** (read by hand): whether the picture is the gray room with a ball that vanishes into it (the furnace NOTE is a statistic; a PPM or text picture is read by eye); whether a change to a package is the right one, which package the change belongs to and why (REPORT.md's sixth section against the design's H1 to H7: memory, a list cap in the CAD types, soft float, no `Decode` or `Encode` on the chip, one Program, 10,000,000 steps a call, the stale hash); and whether the leg's `main.c` or its `computer.txt` is honest (a `computer.txt` that does not run the Program the chip ran passes 6.4 only if it saves the same bytes). `wb run` opens only a file's first Program: the check runs the first top-level Program file `check.sh` finds, so a leg whose chip Program is not in it fails 6.4 with a message that says so.

**Not verified here.** No leg has run and the check has not run against a real QEMU; the tests use a stub `wb` and a stub `./run.sh`. The first real run may find that the sandbox needs a write allowance (ESP-IDF writing a Python cache or a tool cache outside the leg folder) or a read of something outside `~/esp` (`/opt/homebrew/bin/python3.12`, which `~/esp/bin/python3` links to, is under the system's readable folders on this machine): read the leg's `stderr.txt` and the console, widen by one path, and record it here.

## Traps

- **`gpu-tracer.js` says `no wb at <leg>/bin/wb`** → the leg has no pinned copy (a hand-made folder): name a release `wb` in `$WB`. (confirmed 2026-12-21)

- **A motion leg is refused with `carried package ... does not exist`** → `tasks/motion.carry` is read relative to the trial folder (its parent's sibling `2026-12-17-r1a/` must exist) and `~` is not expanded; use a relative or absolute path. (confirmed 2026-12-17)
- **The audit's own-words list shows `lens` and `glass` in a motion leg** → the carried CAD package holds rung 1's lens shapes; the motion leak list scans only the request and the given files, so that is information, not contamination. (confirmed 2026-12-17)
- **Only the first part of a leg's text is found** → `wb run` opens only a file's first Program; read the others with `wb bench play <file> --program <name>`. (confirmed 2026-12-17)
- **A builder field called `name` is refused (A063)** → every builder value already has `name`, the Program's; call it `title`. (confirmed 2026-12-17)
- **The adapter's probe says `its language declares no views` (WB022) under `wb run`** → a Program with no `ui` cannot be opened by the page; the probe is played with `wb bench play probe.bench --program <name>`. (confirmed 2026-12-17)
- **The audit reports `ladder` or `rung` in a leg's own words** → those are the leak list's words, found in the leg's own tool inputs (a scratch folder named `...ladder...` does it); the leg folders live in `~/wb-trials/`, whose names hold neither. (confirmed 2026-12-17)
- **A rung 6 check says `6.2 pending`** → `./run.sh` exited 5: no ESP-IDF or QEMU where the check runs. Run `check.sh` on a machine with `~/esp` (`scripts/esp32-spike/README.md` installs it); 6.3 and 6.4 are pending with it. (confirmed 2026-12-17)

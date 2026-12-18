# Ambition ladder, phase 2: rungs A, 3 and 4 as blind legs (2026-12-17)

Design: [the ladder test](2026-12-16-ambition-ladder-test-design.md). Phase 1: [findings](2026-12-17-ambition-ladder-phase-1-findings.md). Harness: `scripts/guide-trial/ladder/` (README). Trial dirs `~/wb-trials/2026-12-17-ra` (motion), `-r3a` (lens in 3D), `-r4a` (tracer). Every figure is `scripts/guide-trial/tally.sh <dir>` or the leg's `<leg>.run/check.txt`. Carried: r1a Sonnet's `packages/cad` (all three rungs), r2a Sonnet's `packages/lens` (rung 3). One leg per model per rung (Sonnet, Haiku, Qwen).

## Results

| Rung | Leg | Wall | Checks | Judge R/W/L | Carry diff | Note |
|---|---|---|---|---|---|---|
| A motion | Sonnet | 3.4 min | 6/7 | 4/4/4 | cad P, 226 lines | A.2 fails: no query exported |
| A motion | Haiku | 8.8 | 6/8 | 5/4/4 | cad P, 155 | A.2 fails; the leg's own `checks/bad.bench` (a deliberate negative test) trips the page-diagnostics step |
| A motion | Qwen | 27 | 5/7 | 4/4/4 | cad P, 10 | A.2 fails; no `page.html`, no `REPORT.md` |
| 3 lens in 3D | Sonnet | 11.6 | 9/9 | 4/4/4 | cad P 127, lens P 60 | 3.2, 3.3 (worst 0.000%), 3.4 (worst 0.083%) pass |
| 3 lens in 3D | Haiku | 21 | 9/9 | 4/4/5 | cad P 53, lens P 10 | all pass (volumes worst 0.051%) |
| 3 lens in 3D | Qwen | 33 | 7/10 | 3/2/3 | cad P 426, lens E | adapter got no points (no query exported) and a volume line the reader could not parse: 3.2 to 3.4 absent |
| 4 tracer | Sonnet | 27 | 6/6 | 4/3/4 | n/a | furnace 4.2 passes (-0.02%, read from the surface's reference floats; no CPU image); one function |
| 4 tracer | Haiku | 16 | 6/6 | 4/4/4 | n/a | furnace passes, but on a flat 255 white image: the check said nothing |
| 4 tracer | Qwen | 27 | 4/6 | 2/3/2 | n/a | furnace fails (-7.3%); no CPU path; no `page.html`, no `REPORT.md` |

Qwen's walls are one third of phase 1's (84 and 51 min), on tasks of similar size: the variance is large, so the phase 1 figures are not a rate.

## Findings

1. **The carried CAD package exports only types, so rung A's membership check could not run for any model, until the request said what the package is for.** Its time functions (`placedAt`, `volumeOf`, `flatten`) are `pub`, which is private to the package (A005); no first-run leg exported them. Ben's ruling (2026-12-17): rung 1 stays as it produced, because it is the pure result; the motion agent should know it is not adding motion in a vacuum. `tasks/motion.md` gained one sentence: "I want to use it to make animations of scenes built with my CAD tool, and my other programs will import it." Rerun in `~/wb-trials/2026-12-17-ra2`: **Sonnet 8/8 in 4.3 min (cad P, 47 lines; first run 226), Haiku 9/9 in 8.0 min (P, 30 lines; first run 155), A.2 passes for both; Qwen 6/7 in 5.8 min (P, 41 lines), A.2 still fails.** Qwen's rerun left `page.html` and `REPORT.md` this time, and met the stale-hash warning K006 26 times against 2 for Sonnet and Haiku. The first runs (`2026-12-17-ra`) stay as the baseline: a purpose clause is a larger lever than any model difference. Open from Ben's question: whether a new package can add a ray-in-solid query to the CAD package without editing it (`cad` exports the recipe as data, the `Step` union and the builders, but `flatten` and `Prim` are private, so an outside package would rewrite `flatten`); not yet run. The license side of modifying an imported package: the manifest already has `license`, a required `LICENSE` and `origin`; the notices tooling is a later leaf (not filed yet).
2. **Extension is cheap for Sonnet and Haiku, by edit.** Rung 3 changed both packages in place (P) in every leg: nobody forked. Qwen edited cad by 426 lines and left the lens package alone (E).
3. **No Qwen leg left a `REPORT.md` or a `page.html`** in rungs A and 4 (rung 3's Qwen leg built a page). Its tracer had no CPU path at all although the request asks to render without a graphics card, and its furnace fails by 7%. The judge's 2/3/2 agrees with the checks. Pattern across all phases: Qwen is correct where an oracle checks and weak on a broad request.
4. **The furnace check passes a flat white image** (Haiku's tracer). Fixed in the harness: a picture at the top of the range is now reported as saturated. A flat white room is still a pass, since it is a furnace; the main thread reads the image.
5. **Haiku's rung A leg tripped the mechanical page-diagnostics step** with its own deliberate negative-test file under `checks/`. Not fixed: it is the leg's litter, and the check reads what it finds.

## Harness defects found and fixed

- `audit.js` marked Sonnet's and Haiku's rung 3 legs contaminated for Claude Code's own tool-result spill (`~/.claude/projects/<leg slug>/…`) and sandbox placeholder (`~/.claude/tmp/placeholder`). Both are the harness's. A regression test (another leg's project folder still counts) was written first.
- `adapter.sh collect` for rung A read its lines through `probe-spec.js extract`; the merge of three agents' versions dropped that and a test caught it.
- The furnace saturation note above.

## Not done

- Rung 4b (the tracer as a Mac app) and rung 6 (the ESP32), per the design's phase 3 (the 4b task files do not exist).
- Rung 4's GPU against CPU (check 4.4, reported not passed): the command is in each leg's check output; the main thread has not run it on the Mac GPU. The same goes for scene 2 and the other scenes of the furnace, which the check cannot select.
- The pictures of the nine legs were not read (only the judge's scores and checks). Read each part's own views before choosing a carry for rung 4b.
- The rung 3 carry (r2a Sonnet's lens package) and rung 4's (r1a Sonnet's CAD package) are my choices; a Haiku swap is a one-line change in `tasks/*.carry`.

## Rung 4 rerun with a gray room (`~/wb-trials/2026-12-17-r4b`, same day)

Ben's question about the furnace: a flat white picture cannot separate a vanishing ball, a clipped exposure and a blank page. `tasks/tracer.files/scenes.md` scene 1 now says "a medium gray, about half as bright as white" (renamed "gray room"; a test holds it), so a room cannot clip and a ball that loses light shows. Rerun, one leg per model; `r4a` stays the baseline.

| Leg | Wall | Checks | Judge R/W/L (r4a) | Furnace 4.2 | One function (4.3) | CAD package |
|---|---|---|---|---|---|---|
| Sonnet | 45 min, hit the 45-min cap (TIMEOUT) but delivered | 7/7 | 4/4/4 (4/3/4) | passes, scenes 1 and 2 at 187.5, 0.00% noise | one function | **edited**: exported `Prim` and `flatten` (two words, rehashed) rather than copy 60 lines |
| Haiku | 13.8 | 7/7 | 2/2/2 (4/4/4) | passes, scenes 1 and 2 at 187.3, flat | two copies | **not used**: built its own geometry; "needs the CAD package to export its geometry, which I did not change" |
| Qwen | 57 (r4a 27) | 6/6 | 4/3/4 (2/3/2) | passes at -0.83% (SE 1.47%), read through the surface's reference floats | two copies, no CPU picture | not read |

- **Sonnet's audit is CONTAMINATED, and the hit is real**: the leg ran `ls /Applications | head -30; ls ~/Library/Caches` early on (looking at the machine). The sandbox denies home reads, so it learned nothing; by the audit's rule the leg is not carried.
- **The furnace result at 187 is believable, and also not airtight**: 187 of 255 is half-white after display gamma, and every path in a furnace returns the room's level exactly, so zero noise is right. A fill that never traced would look the same. Not yet done: render with a ball that keeps 90% and see that its patch darkens.
- **Composition on rung 4 split by model with the same text.** Sonnet edited the carried package to export what it needed; Haiku treated it as read-only and wrote its own geometry. The tracer request lacks the clause the motion request has ("it is mine to change"); adding it, or not, is Ben's call. Qwen's improvement over r4a (judge 4/3/4, page and report left) is one run against one run, so I do not attribute it to the gray room.
- **A screenshot defect, fixed**: `check.sh` took `shot.png` at 4 s, and a heavy Program (rung 3's Haiku, three lenses cut in half) was still checking, so the shot showed only the editor. The wait is 10 s now; that leg's `shot.png` was replaced by a 10-second capture.
- Pictures read so far (Ben): the rung A shots look like plausible workbenches that all roughly match; rung 3 Sonnet's page is right; rung 3 Qwen's is rough (small shared scale and banding; not traced).

## Check 4.8, the prism's F-to-C spread, measured (2026-12-17)

Method: for each leg, a Sonnet agent read the geometry the leg built (the leg chooses its own prism, beam, screen and angle), computed the F (486.1 nm) and C (656.3 nm) landings by exact refraction with the leg's own glass, and measured the band from the leg's own render of scene 3 (made by the leg's documented route; no leg was edited). The oracle's 1.67° applies at minimum deviation; a leg that fixes its own incidence is judged against its own geometry. Scratch work: `~/wb-trials/2026-12-17-q48/` (Qwen) and the session scratchpad (Sonnet).

| Leg | Scene 3 as built | Expected F-to-C spread | From the picture | Verdict |
|---|---|---|---|---|
| r4b Sonnet | a real narrow slit beam (3 mm, 0.3° spread) at 54.1° incidence, near minimum deviation, on a white screen | 1.680° (4.45 mm on the screen) | band runs violet to red, right side; ratio 0.85 to 1.0 (a strict figure is not obtainable: a 3 mm beam blurs each color over the F-to-C separation) | **pass** |
| r4b Haiku | replaced by a black-and-white backlight edge seen through the prism (orthographic camera), at 60° incidence | 1.530° | red to violet, right side; ratio 0.99 to 1.11 | **pass**, on a scene that is not the one requested |
| r4a Sonnet | slit beam at 30° incidence, screen angled for a 48° bend | 0.000°: both lines are totally internally reflected at the exit face (42° against a critical angle of about 38°), the light leaves through the base | no band; fireflies only | **fail** (a real geometry error; r4b Sonnet fixed it) |
| r4b Qwen | a lamp sphere of radius 210 mm overlapping the prism (enlarged from 150 to make its backward estimator find light), the screen 6 mm from the prism corner, a camera that sees the band's place only through the glass | about 1.67° for a pencil beam at minimum deviation (2 mm on the screen) | no band: each wavelength arrives from a wide cone; scratch cameras show a soft shadow edge and a faint reddish tint | **fail** |

- **Qwen as the measurer** (three runs, ledger, each on a leg the Sonnet agent had already measured): Haiku 1.529° expected and a picture ratio of 0.99 to 1.11, pass; r4b Sonnet 1.679° expected, ratio 0.95 to 1.07, pass; r4a Sonnet, the case with no right answer but "no band", found the same total internal reflection and reported a fail, ratio 0. All three match the Sonnet agent's numbers and verdicts. Qwen is fine at a measurement a program's answer decides, and it checked the oracle against the design first each time. One run each, three cases.
- **Cost of the check:** `wb gpu` draws one sample per pixel and a converged picture takes 10 to 30 minutes of one core at 128 by 128 and 64 samples; no leg shipped a scene 3 render except Haiku (`renders/prism.png`). A leg should ship the renders it relies on; the request does not ask for them, and the harness does not require them (an open question for the next phase's check).
- **Scene coverage** (reading the reports; unchecked by the harness): r4a Sonnet and r4b Sonnet delivered all five scenes; r4a Haiku four of five (scene 4 not built: forty parts exceed the carried CAD package's 16-shape cap, whose `opsOf` silently drops the rest); r4b Haiku scenes 1 and 2 and a changed scene 3 (scenes 4 and 5 not built; it names the caustic as the hard part). Checks 4.6 and 4.7 are recorded, not scored (leaf `XWLalG`; the design's update note).

## Rung 4 rerun with "it is mine to change" (r4c, 2026-12-17)

`tasks/tracer.md` now says the CAD package is "mine to change", as the motion task does (assertion first, then the edit; guide-trial suite 218 of 218). Legs in `~/wb-trials/2026-12-17-r4c`, same gray room as r4b. Reproduce: `WB_TRIAL_DIR=~/wb-trials/2026-12-17-r4c ./setup.sh tracer <model>` then `./run.sh tracer <model>`; `check.sh`, `ladder/audit.js`, `ladder/carry-diff.js` and `judge.sh` on each leg.

| Leg | Wall | Checks | Judge R/W/L | cad edit | Notes |
|---|---|---|---|---|---|
| Sonnet | 45 min (the cap), no REPORT.md | 5/9 | 4/3/4 | P, 1330 lines; put `tracer.bench` inside the cad package | the package's own examples fail WB006 (`grayRoom` undefined); furnace +8.2% with a 20% standard error on the reference floats; a stray `spike.bench` |
| Haiku | 27 min | 5/7 | 2/2/3 | P, 12 lines (exported five declarations, rehashed) | furnace corners black (fail); stray `tracer.src.bench` fails `bench check`; scene 4 not built, scene 5 without its caustic |
| Qwen | 27 min | 8/9 | 2/2/2 | P, 780 lines | furnace passes on reference floats only (+0.00%); no `page.html`, no CPU path; programs are shader machinery |

- **The clause changes behavior.** In r4b Haiku did not use the CAD package; here it read it, exported five declarations and rehashed. All three legs edited cad. Whether the clause caused it is an inference from one run each.
- **No leg is a clean carry.** Sonnet and Haiku fail the furnace and Sonnet left no report at the cap. Audit is clean for all three. The rung 4 carry for 4b stays open; the strongest design is still r4b Sonnet, which is audit-contaminated for a harmless `ls ~/Library/Caches`.
- **Furnace is not settled by these runs.** The check reads the reference floats of the default scene only, so scene 2 and the other scenes are unread.
- Qwen's ledger row is judged mixed.

> **Correction (2026-12-17, Ben's question):** the r4c Sonnet furnace "fail" (+8.2%, 20% standard error) was the check, not the leg. The leg has no image where `check-tracer.js` looks, so the check read the interpreter's reference floats at one sample per pixel, which are noisy. Sonnet's own renders `tracer-sonnet/out/c-gray.png` and `c-clear.png` (128 by 128, read with `native/png.js`, center 10% patch against four corner patches, green channel) give center 187.4 against corners 187.3, +0.05%, so scenes 1 and 2 both vanish into the room. The same read-the-reference path applies to the Haiku (black corners) and Qwen (pass) rows above; those two I have not re-read from their own images. The check should prefer a leg's own PNG renders, wherever they are, over the reference floats.
>
> `check-tracer.js` now reads a leg's PNGs from `out/` as well as `renders/`, names the gray room as scene 1 and prefers "clear" for scene 2 (assertion first). Rechecked: r4c Sonnet passes 4.2 on both scenes from its own renders (center 187.3 against corners 187.5, -0.09%). Haiku (black corners) and Qwen (+0.00%) still come from the reference floats, as those legs saved no PNGs.


## Rung 4 ceiling probe: one Opus leg (r4d, 2026-12-17)

`WB_CEILING_PROBE=1` lets `setup.sh` and `run.sh` take `opus` (tests first, guide-trial suite 220 of 220); Opus legs are never tallied with the ordinary readers'. Leg: `~/wb-trials/2026-12-17-r4d/tracer-opus`, the r4c task text, a 90-minute cap. Reproduce: `WB_CEILING_PROBE=1 WB_TRIAL_DIR=~/wb-trials/2026-12-17-r4d ./setup.sh tracer opus`, then `LEG_TIMEOUT=5400 ... ./run.sh tracer opus`.

| Wall | Checks | Judge R/W/L | Audit | cad edit | Furnace 4.2 |
|---|---|---|---|---|---|
| 31 min | 6/7 (the one fail: `book/quick-start.md` names examples `prism`, `marbles` that don't exist, M002) | 4/4/4 | clean | P, 104 lines | scene 1 +0.00% from its own render (188 of 255) |

- **It delivered everything:** five scenes plus a sixth (`spot`, the burning glass's focus close up), one function behind both the CPU and the GPU surface (4.3), a check story of 18 passing commands, and its own cross-checks (reference against CPU within half an 8-bit step; the lens light against a separate Python ray trace within 0.1 to 1.5%).
- **So the ceiling is not the model.** The failures of the Sonnet, Haiku and Qwen legs (scene coverage, a lamp shaped to fit an estimator, a missing page) were capability and tooling. The things Opus could not do are the kit's: it never compiled its shader on a driver ("WebKit and Brave both fail to start in this sandbox"), and its GPU picture cannot accumulate.
- **Docs findings from its report:** `gpu.md` does not say a picture cannot build up over time (a recipe would have saved the most time); each `surface` is its own WebGL canvas and browsers keep about 16; `inout` is refused in a GPU function (R002) and the docs don't say so; `[gpu.control]` allows `indexed()` and `wb gpu` refuses it (R003); `wb gpu` gives no progress on a slow shader.
- **Qwen's r4c row:** the run ended on a server crash ("the inference engine stopped unexpectedly", about 27 minutes in), not a decision to stop; the ledger notes say so.
- **Your GLSL error in Haiku's and Qwen's pages** is not reproduced: Haiku's surface compiled and ran on the Mac GPU in WebKit (`gpu-parity` pixel, black `0 0 0 1`, worst difference 0). Waiting on the error text.

## Rung 6: the tracer on an ESP32-C3 under QEMU (r6a, 2026-12-17)

Harness: `tasks/tracer-esp32.*`, `ladder/check-tracer-esp32.js`, carry r4d's Opus `cad` and `tracer`, the gray room only. Reproduce: `WB_TRIAL_DIR=~/wb-trials/2026-12-17-r6a ./setup.sh tracer-esp32 <model>`, `./run.sh tracer-esp32 <model>`, then `./check.sh <leg>`, `ladder/audit.js`, `judge.sh`. Three first-run harness defects were fixed on the way (replay called with `--program`, which the replay form refuses; a picture sent as serial text counted as no picture; the entry was the first `.bench`, not the file declaring the chip's Program), each with a failing test first (guide-trial suite 250 of 250).

| Leg | Wall | Checks | Judge R/W/L | Packages | Chip picture |
|---|---|---|---|---|---|
| Sonnet | 2.5 min | 5/5 | 4/4/4 | E, E (K006 x4) | 32 by 24, all 188; sent as hex text, `chip.ppm` built from the serial output |
| Haiku | 7 min | 5/5 | 4/4/3 | E, E (K006 x2) | sent as text, `picture-from-serial.png` |
| Qwen | 17 min | 6/6 | 4/4/3 | cad E; tracer P, 200 lines (the Program sits inside the package to `use "trace.bench"` by relative path); K006 x8 | the chip saved `grayroom.ppm` (5197 bytes), byte-equal to `wb run`'s |

All three audits are clean. Chip runs under QEMU: peak stack 3.7 to 8.3 KB of 32 KB; memory 48 KB (Sonnet and Haiku) and 100 KB (Qwen) of 155,648 bytes; no leg hit R011 in its final run.

- **The rung did not press the packages.** Hypotheses H1 (memory), H2 (a list cap in the CAD types), H3 (soft float) and H5 (one Program, no composition) never forced an edit: the picture is a small flat gray (a ball that vanishes into a uniform room), so any renderer is right and nothing needs shrinking. Two legs changed no package; Qwen's P is where it put its own Program. A harder scene (the clear ball, the prism, a larger picture) is what would press H1 to H3; the design chose the gray room, and that choice is why rung 6 was easy.
- **Qwen was the only leg whose chip saved a file** (a PPM through the Program's own save); the other two sent text over serial and converted on the computer. Both are valid readings of "sent back to my computer over the serial line"; 6.4 is byte-compared only for a saved file and a note otherwise.
- **Not measured:** silicon time (QEMU `-icount` times are instructions, not time), the chip's picture by eye, and Qwen's server stability (this run stopped normally).
- Qwen ledger row `01a28775` is judged pass.

## Rung 4b: the tracer as a Mac app (r4m, 2026-12-17)

Harness: `tasks/tracer-mac.*`, `ladder/check-tracer-mac.js`, carry r4d's Opus tracer packages plus `scenes.bench`, `render.bench`, `glasses.csv`. Legs in `~/wb-trials/2026-12-17-r4m`. Reproduce: `WB_TRIAL_DIR=~/wb-trials/2026-12-17-r4m ./setup.sh tracer-mac <model>`, `./run.sh tracer-mac <model>`, `./check.sh <leg>`, `ladder/audit.js`, `judge.sh`. No Qwen ran (the Qwen 4b leg is not run).

| Leg | Wall | Checks | Judge R/W/L | Audit | Program exported |
|---|---|---|---|---|---|
| Sonnet | 2.9 min | 10/10 | 4/4/4 | clean | `marbles` (scene 4), `main.c` 38 lines, CPU engine forced, `--budgets strip` |
| Haiku | 12.5 min | 9/10 | 4/4/4 | contaminated: `~/.cache/wb/c` (wb's own compile cache) | `grayRoom` (the first `pub let` of `scenes.bench`) |

- **Speed (trigger b) is not measured.** Sonnet's app ran 256 frames headless in 1.78 s (about 144 steps a second at 480 by 360, `./marbles --headless --fast --frames 256`, nothing else running). I did not time the page's GPU surface at the same size and samples per pixel, so there is no ratio and I cannot say whether the 10-times bar is crossed. What both legs reported without being asked: the app has no GPU path, so the `surface` strips and the engine control do nothing there ("as fast as the page" cannot be met by the CPU alone), and `native.md` does not say what that costs a Program drawn on the GPU. Neither leg reached for threads, a web view or Metal in `main.c`.
- **Haiku's "blank shot" is not a defect.** Its Program is the gray room, a uniform picture, so a one-color shot is the right answer; the check's blank test should not fail a uniform scene (a real finding on the check, not fixed here).
- **Check fix:** the reach scan counted the `platform_*.m` files `wb export` writes (they use `dispatch_async`) as the leg's own threads; it now reads only `main.c` and the leg's own `.m`, `.mm` and `.metal` (test first, guide-trial suite 251 of 251).
- **Docs findings from the legs:** a page's Program can be exported as is only if it is a typed top-level `pub let` of a literal builder chain (a `let` that adds a step later loses the Controls: "names no place of the builder"); `start.md` shows a `pub let` with no type but A034 asks for one; `wb export --help` after a file name says "not in this build"; `wb bench play --program` conflicts with `--replay` and only the usage text says so.

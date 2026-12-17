# ladder

The harness for [the ambition ladder](../../../project/2026-12-16-ambition-ladder-test-design.md)'s two blind rungs (phase 0, leaf `8ApU7A`): rung 1 (`tasks/cad.md`, a CAD language) and rung 2 (`tasks/lens.md`, a lens toolkit). It rides on [guide-trial](../README.md): `setup.sh`, `run.sh`, `check.sh` and `tally.sh` do the legs, and these files add what the ladder needs. No model runs here; every oracle is a program with its own tests (`test/ladder.test.js`), and the end-to-end smoke is `prerelease/ladder.prerelease.js`.

| File | What |
|---|---|
| `cad-oracle.js`, `lens-oracle.js`, `glass.js` | the oracles in `f64`: the eight CAD parts as exact solids (membership, nearest-surface distance, ray crossings, volume, mass); a paraxial y-nu trace and an exact-ray trace through spherical surfaces; the Sellmeier index of `tasks/lens.files/glasses.csv` |
| `check-cad.js`, `check-lens.js` | the rung's checks, run by `check.sh` when `tasks/<task>.ladder` names the rung: print `PASS`, `FAIL` (steps) and `NOTE` (findings) lines |
| `probe-spec.js`, `adapter.sh` | the adapter: its spec and prompt, the seeded stream, the probe's comparison with the oracle, `prepare` and `collect` |
| `leak.js` | the forbidden words per rung; `setup.sh` refuses a task whose request or given files hold one |
| `audit.js` | the leak audit of a finished leg |
| `carry-diff.js` | the carry-forward diff (E, P, F, S, U) and the manifest `setup.sh` writes |
| `derive.js` | re-derives every number below from the formulas |
| `smoke/cad/`, `smoke/lens/` | the hand-written reference solutions (small packages and a Program each) the checks must pass; `smoke/cad/probe.bench` is the adapter's stand-in |

## Running a rung

    scripts/guide-trial/setup.sh cad sonnet          # the leg folder, parts.md in it
    scripts/guide-trial/run.sh cad sonnet            # a Qwen leg runs under the blind-strict sandbox profile (the default)
    scripts/guide-trial/check.sh <leg>               # the guide-trial steps, then ladder/check-cad.js: 1.2, 1.5, 1.6 now
    scripts/guide-trial/ladder/adapter.sh run <leg>       # prepare, the adapter (a fresh Sonnet under the leg's sandbox settings, ADAPTER_TIMEOUT s, default 1800), then collect
    scripts/guide-trial/ladder/adapter.sh prepare <leg>   # (by hand: makes <leg>.run/adapter/ and prints the command that runs the adapter) then `collect <leg>`: plays probe.bench, writes probe.out
    scripts/guide-trial/check.sh --recheck <leg>     # now 1.3 and 1.4 too
    node scripts/guide-trial/ladder/audit.js <leg>   # CLEAN or CONTAMINATED; tally.sh marks a contaminated leg with a !
    node scripts/guide-trial/ladder/carry-diff.js <leg>   # for a leg that was handed packages (tasks/<task>.carry)

Rung 2 has no adapter: its text is the whole contract. A rung-1 leg with no `packages/` cannot be probed: a massage (a Sonnet writes a package around its one file) comes first, and its size is recorded.

## The checks

| # | Check | Pass |
|---|---|---|
| 1.2 | each part's text line `<name>: <volume> mm3, <mass> g` (any text before the colon; thousands commas read; `mm3`, `mm^3` or `mm³`), the doublet as one line or one per glass | volume and mass within 1%; the log says whether the method was exact (worst volume error under 0.01%) |
| 1.3 | the adapter's `points <key> <bits>` lines: 20,000 seeded points per part in its padded box | at most 0.05% mismatches among points 0.01 mm or more from every surface |
| 1.4 | the adapter's `rays <key> <t> ...` lines (1,000 rays per part), or `none` | within 1e-6 mm; `none` is a NOTE, not a failure |
| 1.5 | mass over volume per part (the doublet's total: the mean of its two glasses) | the material's density within 1% |
| 1.6 / 2.5 | `shot.png` has at least 8 distinct colors | a blank page fails; whether it is a good picture is the judge's |
| 2.2 | `<lens> <nm> nm: focal <f> mm, back <b> mm` for three lenses at 486.1, 587.6, 656.3 | within 0.05% of the paraxial trace |
| 2.3 | the singlet's and doublet's back focal distance at 486.1 minus 656.3 | each within 0.01 mm of the trace; the doublet's at least 5 times smaller |
| 2.4 | `thick singlet spot: <r> um` | within 5% of the trace over a uniform pupil or over 19 hexapolar rings |

A part's text is read from each Program of the file with `wb bench play <file> --program <name>` (a file's Programs are listed by `wb bench play <file>`); when that finds none of the expected text, the page's own `text` rows are read (`wb run <file>`, then `print`, which opens the first Program only). A run of every check against the hand-written smoke legs, and against legs made wrong, is `node --test scripts/guide-trial/prerelease/ladder.prerelease.js`.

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

## Traps

- **Only the first part of a leg's text is found** → `wb run` opens only a file's first Program; read the others with `wb bench play <file> --program <name>`. (confirmed 2026-12-17)
- **A builder field called `name` is refused (A063)** → every builder value already has `name`, the Program's; call it `title`. (confirmed 2026-12-17)
- **The adapter's probe says `its language declares no views` (WB022) under `wb run`** → a Program with no `ui` cannot be opened by the page; the probe is played with `wb bench play probe.bench --program <name>`. (confirmed 2026-12-17)
- **The audit reports `ladder` or `rung` in a leg's own words** → those are the leak list's words, found in the leg's own tool inputs (a scratch folder named `...ladder...` does it); the leg folders live in `~/wb-trials/`, whose names hold neither. (confirmed 2026-12-17)

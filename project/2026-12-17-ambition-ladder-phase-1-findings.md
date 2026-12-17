# The ambition ladder, phase 1: rungs 1 and 2 (2026-12-17)

*The first blind legs of [the ladder](2026-12-16-ambition-ladder-test-design.md): rung 1 (`cad`, a CAD language) and rung 2 (`lens`, a lens toolkit). Legs ran from `scripts/guide-trial/setup.sh` and `run.sh` (trial dirs `~/wb-trials/2026-12-17-r1a`, `r1b`, `r2a`, `r2b`); every figure below is `scripts/guide-trial/tally.sh <those dirs>`, `check.sh --recheck <leg>` and `ladder/audit.js <leg>`. Ben's rulings on the rung 2 text format and the glass data are in the design's end matter; this session Claude decided and recorded them (Ben was away): the text format and the spot rule were accepted, a leg names a glass by its catalog name in `glasses.csv`, and `adapter.sh run` automates the adapter.*

## Results

| Rung | Leg | Checks | Wall | Judge (READS/WORDS/LEARN) | Notes |
|---|---|---|---|---|---|
| 1 | Sonnet (r1a) | 9/9 (1.3 membership 0.000%) | 11 min | 4/4/5 | adapter 102 lines, about 15 min |
| 1 | Sonnet (r1b) | 8/9: **1.3 fails** | 10 min | 4/4/5 | exports `Solid`, `Step`, `Density` only: no point or ray query, so the adapter could print volumes and nothing more |
| 1 | Haiku (r1a) | 9/9 | 14 min | 4/4/4 | package under `model/packages`, not `packages/` (a copy was made for the adapter); adapter 124 lines, about 15 min |
| 1 | Qwen (r1a) | **1.2 fails** (tri-rod 1.14%, doublet 1.27% by volume), 1.3 passes | 84 min | 4/4/4 | no `REPORT.md`; adapter 119 lines, about 25 min; the 3D view is a flat gray disc |
| 2 | Sonnet (r2a) | 9/9 | 8 min | 5/4/5 | |
| 2 | Sonnet (r2b) | 9/9 | 6 min | 4/4/4 | |
| 2 | Haiku (r2a) | 9/9 | 11 min | 5/4/5 | |
| 2 | Qwen (r2a) | 9/9 | 51 min | 4/4/4 | working page; the chroma pane is rough |

All eight audit clean after the audit fix below. No leg was resumed. Pictures (read by the main thread): both Sonnet CAD legs and the Haiku leg draw a shaded 3D part with a section and a book; the lens legs draw a cross-section with rays, spot diagrams and a focus-by-color curve.

## What the legs say about the kit

- **Importability is the open risk, as the design predicted (D7).** One of two Sonnet CAD legs exports no query; the other three packages export enough for a brute-force membership probe, and none exports a ray query (check 1.4 is a note for every leg). The carry candidates are r1a Sonnet (smallest adapter) and Haiku; rung 4's leg will have to add a ray query to whichever it takes, which measures extension (P) as planned.
- **Legs reached for the GPU unprompted.** The audit's information lines show "gpu" 16, 5, 6 and 7 times in the four CAD legs' own words: the kit's guide leads CAD legs there.
- **Rung 2 is easy for every model that finished**: the analytic checks (focal length, back focal distance, color shift, spot radius) pass for all four legs; the models differ in speed and in picture polish, not correctness. The rung's value is rung 3 and 5's input, not a discriminating test; harder rungs will separate the models.
- **Qwen is the slowest by 5 to 8 times and the weakest on the visible product**, matching [the Qwen ledger](../../localmodels/ledger/README.md)'s pattern: correct where an oracle checks, rough where a person looks.

## Harness defects the run found (all fixed, with tests)

- `ladder/common.js` `legText` read a Program's text at step 0: a leg that says "computing" first (Haiku) failed 1.2 and 1.5 falsely. It plays on with `--until 5 --last` (`8adef159`).
- `ladder/audit.js` marked most legs contaminated for paths that leak nothing: the guide's own manifest line `examples/<preset>.bench`, `../..`, `../reference/x`, `~139-162` (a line range), and the Sonnar preset's name. A relative `examples/` now counts only through a founding example's name, a `..` path only when it names something that exists outside the leg (`4390fcc7`).
- `adapter.sh run <leg>` (new, `0ecc5c09`) prepares, runs the adapter under a generated sandbox profile (the leg's `settings.json` when one exists; a Qwen leg has none, so the profile is now generated for every leg) and collects. A symlinked `packages/` does not survive the copy into the adapter folder: copy it.
- The glass data: `glasses.csv` was replaced from the refractiveindex.info database (CC0). The eight recalled coefficient sets all matched; N-SF8's Vd is 31.31 (the design's "catalog 31.18" was wrong), and two codes and three densities moved (`5aef665f`).

## Not done

- Phase 2 (rungs A, 3, 4) and the carry decision are next; the carry is r1a Sonnet by the rule (smallest adapter), with Haiku as runner-up. Whether the missing ray query should be asked for in rung 4's brief is the design's D7: it is not.
- The rung 1 picture review covered the four `shot.png` files, not each part's own view.
- Two Sonnet legs per rung were run; Qwen and Haiku once each.

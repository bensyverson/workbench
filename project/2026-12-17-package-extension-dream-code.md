# Package extension: what agents wish for (dream-code experiment, 2026-12-17)

**Question (Ben):** does the language need better ways to extend a package, or should packages be treated as freely writable? Not a failure if two packages cannot compose without modification; a failure if composition is not possible. Folders `~/wb-trials/2026-12-17-dreamext/ext-{sonnet,haiku,qwen}` (brief `brief.md` there; reports in each `REPORT.md`, wishes in `dream/`). Three extensions of r1a Sonnet's `cad` package, written first as wished (`ASSUME:` per assumed feature), then for real: (1) a point-inside and first-ray-hit query on a `Part`, (2) a torus as a new `Step`, (3) `mirror(axis)` and `array(n, dx, dy, dz)` as new steps; variant: the package is downloaded under a license forbidding edits. One leg each: Sonnet, Haiku (subagents), Qwen (ledger run `01a2857f`, pass). Not a blind rung: the agents read `packages/cad/` and the brief.

## Result

| | Sonnet | Haiku | Qwen |
|---|---|---|---|
| Query | new package `partquery` (80 lines) + cad edit: six items `pub` to `export`, line-interval code generalized (~25 lines) | new package `cadquery` (38 lines) + cad edit: four items exported | **new package `probe` (432 lines), no cad edit**: re-reads the exported `Part`/`Solid`/`Step` chain and reimplements `flatten` (~130 lines) |
| Torus | cad edit, ~75 lines | cad edit, ~75 | cad edit, ~120 |
| mirror, array | cad edit, ~70 | cad edit, ~50 | cad edit, ~46 |
| No-edit license variant | argued, not built: fork cad | argued, not built (difficulty 5) | attempted (`packages/repeat`): E001, A067; fork or do without mirror |
| Difficulty | 3 | 3 | 2 |

## What it says

1. **Composition is possible without editing, at a price.** The query is a function over data the package already exports (`Step`, `Solid`, `Part`), so a new package can do it. The price is rewriting the evaluator (Qwen: ~130 lines; Sonnet and Haiku preferred to export the existing one). So the answer to "is composition possible" is yes for queries over existing data.
2. **New shapes and new steps are not possible without editing.** `Step` is a closed union and its interpreters (`flatten`, `primIntervals`, `sdOp`, `isShape`) are closed code. All three legs edited cad for the torus and for mirror and array. A `Solid` also cannot be rebuilt from a computed `[Step]` (A063, A064), so a downstream package cannot even wrap what it cannot extend.
3. **What the kit already gives an editor.** An exhaustive `match` over the union: adding a case produced A022 at every site that must change, including one in another package. Bench's checker is a good guide for an edit made in place. Qwen: "the checker pointed at exactly the right places".
4. **Visibility is the sharp edge.** `pub` stops at the package boundary (A005); only `export` crosses; a `pub language` needs a builder in the same package (A067). Every leg's first assumption (`use cad { flatten }`) failed.
5. **The wishes converge:** open unions or a shape registry (all three), a `wrap`/`override` hook on a function every consumer goes through (Qwen), a `Solid.from(material:, steps:)` constructor (Sonnet), a visibility level between `pub` and `export` (Sonnet).
6. **Nobody wished for a package manager.** The wishes are about the language (open unions, wrapping), not versions, remotes or upstream tracking. With the hash friction (K006, fixed by `wb package hash`) and the license leaf (`uU1Bpx`), the evidence so far supports: **treat packages as freely writable by default; record origin and license; add a seam only where the same edit repeats.** The torus and mirror edits are the repeating kind (new shape, new step), so an open union or a shape registry is the first candidate seam. This is a recommendation, not a ruling.

## Defects found in the cad package (r1a Sonnet's, not the kit)

- `opsOf` silently drops ops past 16 (`[Op max 16]`; Qwen also found the render cap truncates with no finding), and the shape check counts source steps, not the copies a mirror or array makes.
- A mirrored copy of a chain that cuts can cut the original across the mirror plane (Haiku).
- A step budget (N015) and the GPU uniform budget (R008) bit the torus and array edits: Sonnet had to cut `[Op max 64]` to 32.
No leaves filed: it is a carried leg's package, not the kit.

## Not done

- The no-edit variant was argued, not measured, by two legs; a leg that actually forks and uses a closed package is the carry diff's F.
- No leg tried a Delivered package (where the hash check is an error, not a warning).
- One leg per model; Qwen's report is the most precise, which is one run.

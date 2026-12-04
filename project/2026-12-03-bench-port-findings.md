# Findings: Lens Bench and Scene rewritten in Bench

*2026-12-03, session 39, leaf `i0KTnc`. [Plan](2026-12-03-bench-port-pressure-test-plan.md), [harness](../scripts/bench-port/README.md). Four blind legs; their code and reports are in `scripts/bench-port/legs/<leg>/`. Rerun a score with `node scripts/bench-port/check.js <lens|scene> scripts/bench-port/legs/<leg>`.*

## Result

**Bench carried both computations on today's kit, with no kit change.** Every entry matched the original JavaScript, a few only under a proposed signature that reshapes values.

| Leg | Declared signatures | With proposals | Strict Bench / CPU tier (declared) | Difficulty (1-5) | Wall time | Checker runs |
|---|---|---|---|---|---|---|
| scene, Sonnet | 7 of 7 | | 5 / 2 | 2 | 2.0 min | 4 |
| scene, Haiku | 7 of 7 | | 5 / 2 | 3 | 4.9 min | 7 |
| lens, Sonnet | 20 of 23 | 23 | 10 / 10 | 3 | 3.2 min | 13 |
| lens, Haiku | 18 of 23 | 23 | 11 / 7 | 4 | 8.8 min | 22 |

Wall times are each leg's `wall.txt`; checker runs its `log.jsonl`. Legs ran together beside other agents, so times are loose.

> **Corrected 2026-12-03 (leaf `bvZtV6`):** lens Sonnet's `wall.txt` reads 290 s (4.8 min), not 3.2 min. And in the friction table below, a ternary does narrow a `const` tested with `== null`; the legs' failures were `=== null`, a parameter or a member ([the inventory](2026-12-03-bench-feedback-inventory.md)).

> **Corrected 2026-12-03 (leaf `7jbTk1`):** the checker that scored these legs never ran the IR verifier. With it, lens Haiku's declared `curvature` and lens Sonnet's proposed `spotReport` lower to Kernels holding `unknown` types (V003, a kit bug) and no longer count; their emitted code had matched. On this commit's kit and checker the lens legs read: Sonnet 20 of 23 declared and 2 more with proposals, Haiku 19 of 23 declared and 3 more with proposals (without the verifier, both are 20 of 23 declared and 3 more, the kit having changed since the table). Scene is unchanged. Rerun as below.

**What the score overstates.** The harness's signatures already bent around walls a faithful port would hit: `setup`'s closure became a separate entry, geometry error strings became records, the glass dictionary became a list, `camera`'s closures became two functions, and catalog parsing and the optimizer were left out. The harness also declares all of `Math` and has no package, so nothing here tests how a library ships or is called.

## Friction, by how many legs hit it

| Friction | Legs | Smallest change |
|---|---|---|
| Reading an optional struct key as a member is typed present and gives `undefined`; `??` and `== null` on it are refused with false advice. **A soundness hole** (`ge1VBn`) | both lens | type it as possibly empty |
| Returns with different keys do not join, or satisfy a declared type with optional keys | both lens, and the harness builder | check each `return` against the declared type |
| A growable list cannot cross a result inside a list item (or inside `opt`) | both lens | let the bounded crossing, with its trap, go through both |
| Any `push` makes a function CPU tier, though the list has a known maximum (the ray's path) | all four | `push` in a counted Bench loop under a declared maximum |
| No `map`, `filter`, `reduce`, `sort`; the docs do not say which list operations exist | all four | declare them for libraries, and say so on the lambdas page |
| Reading or writing a color string needs the CPU tier | both scene | a hex parse and format, or bounded string reads |
| A constant cannot be built by a function | both scene (one probed), lens Haiku | pure calls in constants |
| Narrowing is lost through a length alias, a member or a ternary | lens Haiku (and Sonnet on destructuring) | narrow these, or document them |
| Fix lines that are wrong, empty (`Callbacks are allowed only in .`) or name another Dialect's calls | three legs | fix the messages |
| The docs teach Dialects and Programs; no page teaches writing a library | all four | a library page |
| A name declared in two files crashed the checker (`KIT CRASH`) rather than refusing it | lens Haiku | a diagnostic |

## The GPU

**No rewrite is near a shader.** No strict-Bench entry passed the GLSL lowering as written: shaders have no f64. The builder's reference, retyped to f32, was still refused on structs and lists, and on `Math.sign` (by its message, any `Math.<fn>` a Dialect does not declare as bare). This check is `kit/lir`'s lowering only.

## Speed

The reference interpreter is slow for a picture: one 64 by 48 frame took 4 to 10 s in the builder's reference and 13 to 33 s as Haiku reported, on a loaded machine. Emitted JavaScript was not timed. **Time it before any plan that has a runtime call a Bench renderer per frame.**

## Verdict and recommendation

1. **Bench is a workable library language; its DX is what needs work.** Both tiers of model finished, and the numerics ported almost line for line. The friction is concentrated at type boundaries and in missing list operations, and the table's changes are specific.
2. Fix the soundness hole first, then optional-key returns and growable crossings: they are what forced every proposed signature.
3. Then build **stage 4, package functions** ([the CPU tier draft](2026-11-27-cpu-tier-draft.md)), with these legs' code as its first customers, and dogfood its draft.
4. **Treat the GPU as a separate design**, not a consequence of "in Bench": f32, structs and lists in shaders, and `Math`.
5. Not yet tested, and needed before runtime JavaScript can be retired: a runtime written in Bench (stage 5), Panels and render functions, the optimizer (a long job), and text parsing (the glass catalog).

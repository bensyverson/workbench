# Findings: Bench modules probe, round 2

*2026-12-04, session 43, leaf `0bsBsX`. Round 1's tasks rerun with fresh legs on [the revised reference](../scripts/bench-lang-trial/drafts/modules2/modules.md), so the rounds compare. [Round 1's findings](2026-12-04-bench-modules-probe-round1-findings.md) list what changed. Files and reports: `scripts/bench-lang-trial/legs/modules2/`.*

## The numbers

Marks with `bash scripts/bench-lang-trial/check-modules.sh <leg folder>`; lines with `wc -l` over the leg's `.bench` files.

| Leg | Difficulty r1 → r2 | GUESS r1 → r2 | STRAIN r1 → r2 | Lines r1 → r2 | Checker flags r1 → r2 | Meets the task by hand |
|---|---|---|---|---|---|---|
| FM, Sonnet | 2 → 2 | 13 → **3** | 2 → 1 | 241 → 199 | 1 → 0 | yes |
| FM, Haiku | 4 → 3 | 13 → 8 | 2 → 2 | 212 → 227 (with its own graph.bench) | 1 → 0 | yes |
| langplay, Sonnet | 3 → 3 | 8 → 9 | 4 → 4 | 296 → 220 | 1 → 0 | yes |
| langplay, Haiku | 4 → 4 | 14 → 10 | 4 → 6 | 254 → 240 | 1 → 0 | **yes** (round 1: no) |

By hand:
- **No string stands for a name in any file.** Both Programs now write `.language(lisp)`, and round 1's `.title("epiano")` is gone (the hooks read `p.name`).
- **Both langplay legs keep the order across inputs**, with one union list. Round 1's Haiku leg broke it.
- **The FM state shrank** from a copy of the whole patch to what running changes: voices, a count and two outputs (Sonnet: four fields).

## What the legs hit

| Finding | Legs | Recommendation |
|---|---|---|
| **The FM task contradicted the reference**: the task asked for copies of the patch in the state, and the reference said the views get `p` | 3 | The task's fault: fix it |
| **`max` has two spellings**: `[<T> max <n>]` in the core, and `<f>: [<T>] max <n>` in a builder | 2 | One spelling, inside the brackets, everywhere: `[<T> max <n>]`, `[<T> min <n>]`, `[<Name>: <T> max <n>]` |
| **Ranges in a function type**, and whether a lambda's result must go through `.clamped()` | 3 | Allowed. A lambda's result is a return, checked like any: into a ranged return type it needs `.clamped()` or a conversion |
| **A data file's name written in module code** (a default language) | 2 of 2 langplay | `<Name>.<id>`, or `.<id>` where the type is known, as an enum's member |
| **Run-time text that should be a data file's name** (a page's `pick` record) | 2 of 2 langplay | A name-typed field of an Event record is checked at the input: an unknown text is refused there (N012), so the step sees only names. `<Name>(<text>)` gives a `<Name>?` |
| **Per-case maxes on a merged input** (8, 8, 4, 8, 8, 4) | 2 of 2 langplay, as in round 1 | Still one max (below) |
| **Value outputs copy fields** of a record the state holds (`analysis`) | 2 of 2 langplay, as in round 1 | `out <port> = <path>`: an output that reads a path in the state, with no copy |
| **A data name's refusal** lists the nearest name, not every name, which the task asked for | 2 | The kit lists them all when there are 20 or fewer |
| **Whether a Program's `let` and a name it writes may share a spelling** (`let lisp` … `.language(lisp)`) | 2 | A bare identifier where a `<Name>` is expected is always a name of that kind |
| **Lambdas in the hooks**: may they read `p`, `st`, file constants? | 3 | Yes: the restriction is on a Program's lambdas only. Say so |
| **Exporting a name**, and two files of one module using each other | 1 | `pub name`; files of one module may `use` each other |
| **Whether a Program's `let` may be typed** (the core asks for full types on top-level declarations) | 1 | It may, and need not: a Program's type is its chain's |

## Calls made (Ben may overrule)

- **One max for a merged input, again.** All four langplay legs over two rounds wanted a max per case. The max sizes a queue; one total sizes it right, and the page keeps the first and the latest of each case. Per-case maxes would be right if a per-kind limit turns out to carry meaning (a flood of one kind starving another). A spelling for it, if Ben wants one: `[<Union> max <n>, <case> <n>]`.
- **Derived outputs (`out <port> = <path>`)** over value outputs as functions: one line per output, no seventh hook, and it is what today's `from: "<state field>"` does, typed.

## Where it stands

The builder, names, labeled arguments, the `language` block and ports have converged: in round 2 no leg guessed at any of them except per-case maxes. What is left is notation and edges, listed above.

Neither probe exercised Program-dependent types (sketch item 8's hardest part, design 2.8 rule 6) or key paths. **The next probe should be a lambda-heavy language whose lambdas' types depend on the Program:** the data workbench or the sequencer, as the design's section 7 says. Give it to fresh legs with these fixes in, before stage 2 freezes builders.

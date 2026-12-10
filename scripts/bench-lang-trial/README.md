# bench-lang-trial

> **Round 8 checker removed 2026-12-09**: `check-r8.sh` and `check-r8-run.mjs` compared a leg with the JS original in `examples/gallery`, deleted with the JS kit (last commit holding them `f17fc1ef`).

> **The ports cannot be rerun as written (2026-12-09)**: `task-*.md` and the `LEG-PROMPT*.md` files tell a leg to read the JavaScript originals under `examples/gallery/` (`fm-synth/fm`, `grotesk/grotesk`, `lens-bench/lensbench/optics`, `playground/langplay`), deleted with the JS kit; restore them from `js-gallery-final` (a git tag) into a scratch folder before dispatching a leg.

A dry blind trial of draft designs for the Bench language. Each blind leg reads one draft and ports the same JavaScript routine into it. Nothing parses or runs: the port and the leg's report are the data. The principles the drafts answer to are in [the Bench language principles](../../project/2026-12-03-bench-language-principles.md).

Drafts after round 9 are edits to [`bench/LANGUAGE.md`](../../bench/LANGUAGE.md), the promoted spec, and drafts after modules7 are edits to [`bench/MODULES.md`](../../bench/MODULES.md), the modules spec.

## Files

- `drafts/round1/`: `a.md` strict TypeScript; `b.md` JavaScript with seven tweaks; `c.md` a small language of its own.
- `drafts/round2/`: `b2.md` JavaScript with eight tweaks (B with the gaps filled, calls on a value, narrowing); `c1.md` the small language with the gaps filled and `if let`; `c3.md` the same with narrowing instead of `if let`. C1 to C3 changes only how an optional is opened; C3 to B2 changes only the look and the library.
- `drafts/round3/bench.md`: C3 revised with [the foundations rulings](../../project/2026-12-04-bench-language-foundations.md) (values and ids, `inout`, failure as a value, sized integers, sets, vectors, no overloading, editions) and round 2's gaps.
- `drafts/round4/bench.md`: round 3 with failure as `fails` / `fails <E>`, `fail` and `try` (Ben, 2026-12-04), the `inout` pattern, `match` as an expression, any declaration order, and round 3's gaps.
- `drafts/modules1/modules.md`: defining a language in Bench (types, names, builders, the `language` block, ports, files, params), on round 4's core; the reference [the native definitions design](../../project/2026-12-04-bench-native-definitions-design.md) is probed with.
- `drafts/round5/bench.md`: round 4 with `try` in any expression, `fail` as an expression that never gives a value, the `inout` pattern with one state record, `fails <E>` shown carrying data, union patterns by field name, top-level constants computed before the run, and round 4's smaller gaps (slice bounds, `-0 == 0`, `() =>`, `[]` where typed, spaced placeholders).
- `task.md`: task 1, porting Grotesk's `prims.js` plus `nameOf` and `shape`, with the rules and the report's sections. `task-synth.md`: task 2, the FM synth's envelope, graph and pitch helpers. `task-calc.md`: task 3, the playground's calculator evaluator (recursion, failure, a closure's counter). `task-peg.md`: task 4, the playground's PEG runner and the branch of `analyze` that reads its result (`fails <E>` where the caller branches). `task-optics.md`: task 5, Lens Bench's ray tracer (the first numeric task).
- `task-modules.md`: the rules and report sections of a module task; `task-fm-module.md` (the FM synth, with a lambda and params added) `task-langplay-module.md` (the playground, the non-game leg) and `task-data-module.md` (the data workbench, whose Programs decide their columns' types): each describes a workbench in words, for a leg to define as a module plus one Program. `check-modules.sh <out>`: the edition line, leftovers of the JavaScript Definition API, types in strings, quoted step arguments, and the GUESS and STRAIN counts.
- `drafts/modules2/modules.md`: round 1's reference revised from [its findings](../../project/2026-12-04-bench-modules-probe-round1-findings.md) (the Program's name, names from data files, hooks' bodies, `text` and views get `p`, order across inputs).
- `drafts/modules3/modules.md`: round 2's reference revised from [its findings](../../project/2026-12-04-bench-modules-probe-round2-findings.md) (limits inside brackets, data names in module code and from text, derived outputs, ranges in function types); never probed on its own, since modules4 followed it before a run.
- `drafts/round6/bench.md`: round 5 with [its table](../../project/2026-12-04-bench-language-trial-round5-findings.md) adopted (`inout` changes survive a failure, recursive unions, string order by code point, hex and `\r`, widening conversions, list `startsWith`/`lastIndexOf`/`truncate`, `m[k, default:]` as a place, `{n:,}`, tuples in `for`) and unconstrained generic functions.
- `drafts/modules4/modules.md`: modules3 plus names that carry a type (`name <Name><T>`, `[<Name><T>: <T>]`, `shared`), union-list builder fields that keep the order across steps, `reads(<lambda>, <Name>)`, names from a file glob, and params waking a demand clock; on round 6's core.
- `drafts/round7/bench.md` and `drafts/modules5/modules.md`: round 6 and modules4 revised from [the combined run's findings](../../project/2026-12-04-bench-round6-and-modules-probe-round3-findings.md) (vector order, `toFixed` rounding, `slice`'s default end, `findIndex`, `unwrap`, narrowing of map reads; per-entry `<T>`, a kind that lists its types, one scope for nested builders, names of several kinds). `LEG-PROMPT-R7M5.md`: their rerun's briefs.
- `drafts/round8/bench.md` and `drafts/modules6/modules.md`: the rerun's notation (a literal's place, `..<` precedence, an indexable vector, a builder union's `<T>`, one-field cases unlabeled, a top-level param as its own slider) and namespacing (`<package>.<name>`, `use … { <X> as <Y> }`, agreed with Ben). `task-data-module2.md`: the data task with two library packages whose exports clash. `LEG-PROMPT-M6.md`: its brief.
- `drafts/round9/bench.md` and `drafts/modules7/modules.md`: the core as a prelude that your declarations and imports shadow (`core.<name>` reaches it; Ben's ruling), `use "<package>"` with no braces, `as` on types, `reads` on a stored function value, and a worked example of typed names read back. `LEG-PROMPT-M7.md`: the rerun's brief.
- **Round 8, the first against the real checker:** `LEG-PROMPT-R8.md` (task 5 again, in Bench per `bench/LANGUAGE.md`, iterated against `wb bench check` until `check-r8.sh` passes), `check-r8.sh <leg folder>` (builds or finds `target/release/wb`; checks every `.bench` in the folder; once clean, `check-r8-run.mjs` calls `sag`, `indices`, `codeIndex` and `geometryProblems` against the JavaScript original, and `firstOrder`, `traceRay`, `aimedRay` and `atPlane` on a sample of the ports' goldens (`crates/bench-eval/tests/golden/ports-optics.json`, 1e-12), through `wb bench run`; the tracer's types are the leg's own, so a new shape needs an adapter in the script's `SHAPES`; exit 1 on any finding) and the legs in `legs-r8/<leg>/`. `legs-r8/` sits beside `legs/`, not in it: the corpus tests in `crates/bench-syntax` and `crates/bench-check` hash every `.bench` under `legs/`, and a leg's file in progress would break their golden. Dispatch: below.
- `LEG-PROMPT-M1.md`, `LEG-PROMPT-M2.md`: the brief of a module leg, rounds 1 and 2. `LEG-PROMPT-R6M4.md`: both briefs of the combined run, core round 6 (task 5) and modules round 4 (the data workbench).
- `LEG-PROMPT.md` (round 1, task 1 only) `LEG-PROMPT-R2.md` (round 2, both tasks) `LEG-PROMPT-R3.md` (round 3, task 3) `LEG-PROMPT-R4.md` (round 4, task 3 again) and `LEG-PROMPT-R5.md` (round 5, task 4): the brief each leg gets.
- `legs/<round>/<draft>-<model>/`: each leg's ports and `REPORT.md`.
- `checked/modules<N>/<leg>/`: the **corrected copy** of a module leg (session 51, mod51), beside `legs/` and not inside it, because the corpus tests of `bench-syntax`, `bench-check`, `bench-ir` and `wb-cli` read every `.bench` file under `legs/` (and `bench-syntax`'s goldens list them): every original `*.bench` of the leg, edited until `bench-check` accepts it, plus stubs for the library files the task named and no leg had (`pitch.bench`, `graph.bench`, `analyze.bench`, `csv.bench`, `stats.bench`). The originals in `legs/` are the trial records and are never edited. `crates/bench-check/tests/it/modules_legs.rs` holds every original's codes and broken rules (`ORIGINALS`) and the corrected copies that still do not check (`CHECKED_REFUSED`, each with the rule it waits on); the rest check clean. A leg that reads data has them beside its corrected copy, in `data/` (session 51, dn51: `sales.csv` for the eight data legs, `languages.json` for the two playgrounds); the legs test gives them to the checker as the package's data files. The two cycles the task wording makes (fm.bench and graph.bench, langplay.bench and analyze.bench each use the other) are cut in the stubs by moving `OpName`, `Cable` and `Query` into the library file, which `[decide.file-imports]` requires.

  **The size of each correction** (lines of the leg's own files removed and added; `stubs` is lines written for library files). A correction is a finding: the rules named are what forced it, and a rule that appears in many legs is a rule the draft or its brief taught badly.

  | Leg | Lines | Removed | Added | Stubs | Rules that forced it |
  |---|---|---|---|---|---|
  | modules1/fm-haiku | 212 | 16 | 9 | 30 | `[builder.list]`/`[builder.map]` limits inside brackets, `[settle.hook-shapes]` (`text` takes `p`), `[decide.file-imports]` (cycle), `[settle.param-call]` (`1.0` for a `Param<f64>`), `[port.events]` |
  | modules1/fm-sonnet | 241 | 15 | 8 | 30 | same as above |
  | modules1/langplay-haiku | 254 | 5 | 3 | 71 | `[port.events]`, `[settle.hook-shapes]`, `[decide.file-imports]` (`Query`) |
  | modules1/langplay-sonnet | 296 | 12 | 3 | 71 | same |
  | modules2/fm-haiku | 227 | 15 | 14 | 14 | limits, `[decide.file-imports]` (its own graph.bench cycle), `[port.events]` |
  | modules2/fm-sonnet | 199 | 13 | 6 | 30 | limits, `[decide.file-imports]`, `[settle.param-call]` |
  | modules2/langplay-haiku | 240 | 4 | 2 | 71 | `[port.events]`, `[decide.file-imports]`; Program still waits on data names |
  | modules2/langplay-sonnet | 220 | 11 | 2 | 71 | same |
  | modules4/data-haiku | 665 | 35 | 47 | 6 | `[typed.kind]`, `[settle.parser-choices]` commas, `[lines.statements]`, `[rec.construct]` (one-field case labels), `[arg.one-field]`, `[arg.name-union]`, `[case.new-name]` labels |
  | modules4/data-sonnet | 527 | 13 | 19 | 6 | `[typed.kind]`, `[lines.statements]`, `[map.type]` (`Row()` of an alias), `[absent.narrowing-places]` (`contains` does not narrow), `[arg.one-field]`, `[num.compare-types]` (`f64(<int>)` to compare with an `f64`) |
  | modules5/data-haiku | 452 | 29 | 29 | 6 | commas, `[rec.match-assign]` (an arm `=> return` needs braces), `[arg.one-field]` |
  | modules5/data-sonnet | 424 | 5 | 5 | 6 | `[map.type]`, `[arg.one-field]` |
  | modules6/data-haiku | 472 | 19 | 22 | 41 | commas, `[typed.value]` (an optional read into a value slot) |
  | modules6/data-sonnet | 452 | 3 | 4 | 41 | `[settle.definite]` (a late-initialized `var` assigned in a loop) |
  | modules7/data-haiku | 462 | 2 | 10 | 41 | `[typed.value]` (a sort compares two reads by one name, not two values a lambda took); not done: `[decide.plain-read]` (a kind declared by two fields reads as `T?`) needs a test at nine reads |
  | modules7/data-sonnet | 434 | 9 | 9 | 41 | `[settle.keywords]` (`guard` is a refused word), `[num.compare-types]` |

  The checker was also fixed where the leg was right by MODULES.md and the checker refused it (so these cost the legs nothing): an optional lambda field called after `!= none` (`[value.fields]`), `String(<field>)` of a narrowed name (`[name.text]`), the plain read of a name map when the `language` comes after the function (`[mod.order]`), `name … from` before its `file` (`[mod.order]`), loops and `[new <Name><T>]` lists over a typed field giving typed names, typed keys in a case's `[<Name><T>: <V>]` field, a `[<Name><f64>: (<P>) -> <R>]` map of lambdas, `[<Name><T>: (<P>) -> <T>?]` declaring by result, core `contains`/`remove` on a per-entry map, and a name union as a case's field (`[arg.name-union]`). **What still does not check:** one file, `modules7/data-haiku/data.bench` (A048). The eight data Programs and the two playgrounds waited on data-file names in a Program (`[settle.data-checked]`, GXtglV) and check clean now that their data files are given (session 51, dn51) (session 51, mod51b: how a Program lambda reads a column is settled, `[typed.declaring-field]`: `r[units]` is an `f64?`, before or after the declaring step, and a case's `-> T?` lambda declares by result; all eight data Programs now wait only on `A066`, and `modules7/data-haiku/sales.bench` needed its own `r[units] >= x` after `!= none` corrected to `(r[units] ?? 0.0) >= x`, a leg bug the old `Value?` read had hidden).

## Usage

Dispatch one agent per draft and model with the round's brief, writing into an empty `legs/<round>/<draft>-<model>/`, and save its final message there as `REPORT.md`. Blind legs are Sonnet and Haiku, never Opus. Count the marked lines with `grep -c "GUESS:" legs/<round>/*/*.bench` (and `DIFFERS:`, `REWRITE:`).

### Dispatching round 8

First `cargo build -p wb-cli --release` in the main checkout, and `mkdir` an empty `legs-r8/optics-sonnet/` and `legs-r8/optics-haiku/`. Then start one Sonnet and one Haiku agent (never Opus), each with this pointer (the Haiku one says `optics-haiku`):

> You are a blind leg of the round 8 trial. Open /Users/ben/git/workbench/scripts/bench-lang-trial/LEG-PROMPT-R8.md, copy the fenced prompt under "The prompt" with `<leg>` replaced by `optics-sonnet`, and follow it exactly: it says what you may read, where you write (only /Users/ben/git/workbench/scripts/bench-lang-trial/legs-r8/optics-sonnet/) and what your final message must contain. Read nothing else in the repository that it does not list.

Save each leg's final message as `legs-r8/<leg>/REPORT.md`, then read the legs:

- Run `check-r8.sh <leg folder>` on each folder yourself first: a leg that says it passed and did not is itself a finding.
- Count the marked lines with `grep -c "GUESS:" legs-r8/*/optics.bench` (and `DIFFERS:`, `REWRITE:`).
- Per [dogfooding.md](../../project/dogfooding.md): a leg's guess is friction in our context, not a spec; read each misleading diagnostic against the checker's message and fix the message (TDD) before changing the language.
- The run checks cover four small functions only. `crates/bench-eval/tests/it/ports.rs` compares the main thread's own port to the JavaScript original; a leg's `buildSystem`, `firstOrder` and `traceRay` can be run against the same golden inputs by hand if a finding calls for it.

Findings: [round 1](../../project/2026-12-03-bench-language-trial-findings.md), [round 2](../../project/2026-12-03-bench-language-trial-round2-findings.md), [round 3](../../project/2026-12-04-bench-language-trial-round3-findings.md), [round 4](../../project/2026-12-04-bench-language-trial-round4-findings.md), [round 5](../../project/2026-12-04-bench-language-trial-round5-findings.md). The modules probe: [round 1](../../project/2026-12-04-bench-modules-probe-round1-findings.md), [round 2](../../project/2026-12-04-bench-modules-probe-round2-findings.md). Core round 6 and modules round 3, one run: [findings](../../project/2026-12-04-bench-round6-and-modules-probe-round3-findings.md).

## Traps

- **A placeholder's `<` runs into an operator** (`0..<<n>`, `Set<<T>>`): a leg copied `0..<<pairs`. → Space such placeholders (`0 ..< <n>`) and say the spaces are optional. (confirmed 2026-12-04)

- **A leg's `REPORT.md` write is refused ("Subagents should return findings as text")** → ask for the report as the final message and save it yourself. (confirmed 2026-12-03)
- **Difficulty scores track the model, not the draft** (Sonnet gave 2, Haiku 4, on every draft) → compare marked-line counts and correctness instead. (confirmed 2026-12-03)

The `legs/` originals stay as the trial recorded them, so the four `data.bench` legs of modules6 and modules7 still quote their packages (`use "csv"`); the checker now refuses that with A090, which `crates/bench-check/tests/it/modules_legs.rs` lists. The `checked/` corrected copies use the bare form (`use csv`).

> **Changed 2026-12-10:** the data legs' own `csv` package (and `csv.bench` module in modules6 and modules7) is renamed `csvrows`, because `csv` is now a built-in kit package and a package of that name is refused (A078). The legs are otherwise as written.

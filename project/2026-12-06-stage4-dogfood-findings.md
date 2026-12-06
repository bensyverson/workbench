# Findings: the stage 4 dogfood (workbench files in Bench)

*Session 54, leaf `7EzfFN`. Six blind legs wrote a workbench file in Bench from [kit/bench/WORKBENCH.md](../kit/bench/WORKBENCH.md) at commit `5c9e7c03`, against fixture packages with the gallery's port surfaces. The process is [dogfooding.md](dogfooding.md); the kit and how to rerun it are in [scripts/bench-wb-dogfood/](../scripts/bench-wb-dogfood/README.md). The design is [the stage 4 design](2026-12-05-workbench-files-in-bench-design.md); its section 6 has the rulings below as a "Decided after the dogfood (session 54)" block.*

## The short version

**The design held.** All six legs wrote a file that parses, with the parts, wires, renames, edges and page the task asked for, at difficulty 2 or 3 of 5, and by hand reading every wire fits exactly. No leg wanted a new mechanism. What cost them was **what WORKBENCH.md left unsaid** (what an edge's offset is measured from, which overflow policy to pick, whether a part must be placed), **one inference rule that surprised four of the six** (a top-level `param` of integer literals is a `Param<int>`), **a checker that disagrees with the spec** (A065 against `[wb.part-let]`), and **noise**: the handle stand-ins give 13 to 20 findings a run that look real. The fixes are documentation, three fix-its and a labeled check script; nothing in the design changed shape.

## The legs

Tasks: `camera` (the designed camera: a lens design wired into a scene, a delayed focus request back, millimeters into meters), `survey` (a site, a rover and a tally: a port per declared name, a renamed field, 2-D frames placed by offsets) and `typeset` (the non-game leg: a typeface into two proof sheets). Each by Sonnet and by Haiku. Reports are the main thread's condensed saves, `scripts/bench-wb-dogfood/legs/<leg>/REPORT.md` in the main checkout (uncommitted at the time of writing).

| Leg | Difficulty (1 to 5) | check.sh runs | `GUESS` | `STRAIN` | Lines | Real findings it met |
|---|---|---|---|---|---|---|
| camera-sonnet | 2 | 3 | 2 | 0 | 51 | A007 `Param<int>` at `.objdist(objdist)` |
| camera-haiku | 3 | 1 | 2 | 0 | 39 | none (stand-in noise only) |
| survey-sonnet | 2 | 4 (one was a failed `sed`) | 2 | 0 | 44 | A007 `Param<int>` on two sliders; A065 on `.probe(scout)` |
| survey-haiku | 2 | 2 | 0 | 0 | 39 | A065 on `.probe(scout)` |
| typeset-haiku | 3 | 2 | 1 | 1 | 55 | A034 on a string constant |
| typeset-sonnet | 2 | 4 | 0 | 1 | 42 | A007 `Param<int>` at `.size(size)` |

`GUESS` and `STRAIN` are counted in each leg's workbench file with `grep -c GUESS <leg>/<task>.bench` and `grep -c STRAIN <leg>/<task>.bench` (from `scripts/bench-wb-dogfood/legs/`); lines with `wc -l`; runs, difficulty and findings are from each `REPORT.md`. Three legs marked no or few guesses in the file but named unmarked ones in the report (survey-haiku: three; typeset-sonnet: three; typeset-haiku: two): a process miss, so the comment counts understate the guessing. All six pass `check.sh` (each report, and rerun by hand on copies with the new check.sh, below).

**Per leg, in a line each.**

- **camera-sonnet** guessed `overflow: .keepLast` on the focus request (no rule for choosing) and no offset on the `ahead` to `depth` edge (origins unstated); blamed the wrong line for the A007, because it is reported at the call, not the `let`.
- **camera-haiku** guessed `delay: true` on the loop (correct) and no offset (origins unstated); wrote an edge from `mm` to `mm`, unsure whether a package frame named `mm` is the units package's `mm`; read the stand-in A007 and A033 as wrong part types and went to read the packages.
- **survey-sonnet** guessed `.keepLast` on `taken`, the plate's cell size (1 m) and the edge's direction; asked whether `ground.in.probe.scout` names the declared name or the part `let` called `scout`; hit A065 against `[wb.part-let]`.
- **survey-haiku** hit A065 and made the site `pub`; used package-qualified builders (`site.Site()`), since two packages export `Pos`, which worked; unsure which way the offset points.
- **typeset-haiku** wrote every slider with float literals, having read `[settle.param-call]` (its strain), and full `scale: [1.0], offset: [0.0]`; left the face unplaced and expected S405; hit A034 on `let sample = "..."` and found LANGUAGE.md's JavaScript table showing `let <x> = …` with no type.
- **typeset-sonnet** hit the `Param<int>` A007 on the shared `size`; nearly wrote a list in `to:` (a fan-out from node-graph tools) and wrote two wires from the docs; asked for a fan-out snippet and a split holding a split.

## Cross-leg findings, ranked by how many legs hit them

Counts are of the six reports (`REPORT.md`), read by hand; a leg counts when it names the problem as a misleading message, a guess, a strain or an "unsure" rule.

| # | Behavior wanted, or friction | Legs | Who |
|---|---|---|---|
| 1 | **Tell the handle stand-ins' findings from real ones.** A007 "Expected `int`, found `<Builder>`" at `.part`, A033 "has no member `out`" and A007 on a bare part in a cell read as real | 6 | all |
| 2 | **Know what an edge's offset is measured from, and its scale's unit.** Unsure of `[wb.edge]` or `[wb.frames]`: origins unstated, offset direction, scale between cells and meters, `[1.0]` for 1-D, point against quantity | 6 | all; the offset's origin itself: camera-sonnet, camera-haiku, survey-sonnet, survey-haiku |
| 3 | **A top-level slider that a `Param<f64>` field reads.** `param(<int literals>)` makes a `Param<int>`; the A007 is at the reading call and names no cause | 4 | camera-sonnet, survey-sonnet, typeset-sonnet (hit it); typeset-haiku (avoided it, as a strain) |
| 4 | **A worked snippet for the hard shapes**: a delayed loop with a rename, a fan-out, a split holding a split | 3 | camera-sonnet, camera-haiku, typeset-sonnet |
| 5 | **Know whether a part must be placed in the page tree** | 2 | typeset-haiku, typeset-sonnet |
| 6 | **Declare names on a part without `pub`**: A065 contradicts `[wb.part-let]` | 2 of 2 that declare names | survey-sonnet, survey-haiku |
| 7 | **Choose an overflow policy** (`.keepLast` or `.keepFirst`) | 2 | camera-sonnet, survey-sonnet |
| 8 | **Name a frame that is declared only in a comment** (frames do not parse) | 2 | typeset-haiku, typeset-sonnet |
| 9 | Whether a package frame spelled like a unit (`mm`) is the shared unit | 1 | camera-haiku |
| 10 | Whether a name in `<part>.in.<port>.<name>` can be shadowed by a part `let` of that spelling | 1 | survey-sonnet |
| 11 | A string constant needs a type (A034) though LANGUAGE.md's JavaScript table shows none | 1 | typeset-haiku |

**What the pages steered off** (each leg's "reached for first"): positional `.wire(a, b)`, string port names (`"probe.scout"`), `.wire(from: <part>.<port>)` without `.out`, `.rename("<a>", "<b>")` with strings, a bare-number `scale: 1e-3`, and a list in `to:`. Each was the leg's first instinct and WORKBENCH.md turned it, so none is a finding against the design; the bare `scale:` is the one section 6 of the design asked the dogfood to watch, and the list form held.

**Hand reading against the tasks.** Every file has the parts, wires, renames, edges and page the task names, and every wire fits exactly (the fixtures were shaped so it could). The survey legs agree on the plate edge (`from: <tally>.frame.c, to: <site>.frame.m`, offset `[2.0, 2.0]`), which is right under the new `[wb.edge]` wording. Both camera legs wrote the `ahead` to `depth` edge (millimeters ahead of the first vertex into meters ahead of the camera) with `scale: [0.001]` and no offset, each marked a guess, because **the camera task and fixtures never say where the lens's first vertex sits relative to the camera**: that is a gap in the fixture, not only in the spec (below, "What could tilt it").

## What changed

Each decision, with the options passed over. Behaviors from the table above in brackets.

**a. A `Param<int>` slider where a `Param<f64>` goes [3].** Kept the inference: a top-level `let` has no place, and a use site never settles a type (`[settle.inference-basic]`); passed over typing the `let` from where it is read. **Fixed the message instead:** bench-check's A007 for that case now says "Expected `Param<f64>`, found `Param<int>`: `<let>` is a `param(...)` of integer literals.", with a tip, and a suggested fix-it that rewrites the `let`'s literals as float ones (`crates/bench-check/src/cx.rs`, `int_param_let`; no edit when the `let` writes its type or lives in another file). WORKBENCH.md `[wb.params]` and MODULES.md `[settle.param-call]` each gained a note with a placeholder snippet. Other options weighed: a warning at the `let` (warns on every legitimate `Param<int>`), making `param` literals default to `f64` (breaks `Param<int>` sliders and `[decide.inference]`'s one rule), a doc note alone (the legs had the docs and still hit it).

**b. A065 against `[wb.part-let]` [6].** The spec stands: the handles leaf widens `[settle.program-def]` for workbench files. Today A065 offers the `pub` edit (suggested; the first refused name in a chain carries it, `crates/bench-check/src/chain.rs`), `[wb.part-let]` points at the gap, and WORKBENCH.md "What does not check yet" lists it. Passed over: changing the spec to require `pub` (it marks the workbenches, and a part's `let` is no export), and widening `[settle.program-def]` now (the handles leaf's work, which knows a workbench file).

**c. Edges and origins [2].** `[wb.edge]` now says `scale` is in `to`'s units per unit of `from` and `offset` is where `from`'s origin sits in `to`, and that two frames in one unit with different origins are related by an offset. `[frame.decl]` now requires each frame's doc comment to state its unit, origin and axes (with a placeholder doc line). `[wb.frames]` says plainly that a quantity crosses by the scale alone and a point by scale and offset, with one placeholder line for each. Passed over: an `origin:` field on `.edge` (a second way to say the offset), and leaving it to the frames' tags (they do not parse yet, and a composer still needs the origin in words).

**d. `overflow:` [7].** MODULES.md's `[port.last]` input keeps the latest `<n>` records and `[decide.event-overflow]` makes `last <n>` the only form that drops, so **a wire into a `last <n>` input cannot overflow**: `[wb.wire-options]` now refuses `overflow:` there (S102; the codes table's S102 row says so), and gives the rule for the other case, `.keepLast` when the latest state matters and `.keepFirst` when the order of work matters, and neither when no record may be lost. This matches the retired JavaScript kit, whose S116 applies only to a "reliable" wire, one into an input that is not `keepLast` (`kit/workbench/queues.js`). camera-sonnet's `overflow: .keepLast` on a wire into `focusAt: [FocusAt last 1]` would now be S102; survey-sonnet's on `taken` is legal and, by our reading, needless: the site sends at most 4 a step on a 0.05 s tick into the tally's `max 4`, and the tally steps on demand at each instant a record arrives, so the queue should never pass 4 (to confirm when S116 is built). Passed over: accepting `overflow:` on a `last <n>` wire as a no-op (two ways to write one thing).

**e. A frame spelled like a unit [9].** A package's frame is its own whatever its spelling (`[frame.nominal]`); only a unit imported from `units` is shared. **A package may not declare a frame whose name is a unit it imports** (refused, naming the `use`), stated in `[frame.decl]`, `[frame.unit]` and `[wb.units]`. Why: `<part>.frame.<frame>` has no qualifier, so one spelling must name one frame. Passed over: allowing it, told apart by `<package>.<frame>` (`[pkg.clash]`), which a handle path cannot write. No code: frames do not parse yet.

**f. Unplaced parts [5].** `[wb.page-text]`: a part need not be placed; S405 is only a placed part with no `text`, or a cell placed twice.

**g. Names in a handle path [10].** `[wb.handles]`: after `<part>.in.<port>.`, a name is the part's own declared name or a field, looked up in the part alone, never a local, a slider or another part's `let`.

**h. Snippets [4].** Placeholder-only (no made-up names), each beside its rule: one output wired to two inputs (`[wb.one-wire]`, which now also says there is no list in `to:`), a delayed loop wire with a `.rename` (`[wb.self-loop]`), and a split holding a split with shares (`[wb.page-text]`).

**i. A034 on a string constant [11].** The checker is right: `[lines.constants]` writes `let <NAME>: <T> = <value>`, and only a param or a builder chain takes its value's type. What misled was LANGUAGE.md's `[js.table]` row `const x = …` → `let <x> = …`, true only of a local `let`; the row now gives both, and `[lines.constants]` says the type is required. A034 now says why ("only a local `let` takes its value's") and, for a literal value (a string, an integer, a float, a bool), offers the type as a safe fix-it (`crates/bench-check/src/decls.rs`, `const_type_edit`).

**j. Stand-in noise [1].** `scripts/bench-wb-dogfood/check.sh` now splits the checker's findings on the workbench file into **STAND-IN NOISE** (by code and the handle shapes: A033 "has no member `in`/`out`/`frame`"; A007 "Expected `int`, found `<Type>`" on a `.part(` line; A007 where a type naming `Cell` or `Sink` is expected) and **OTHER FINDINGS**, each with its tip and a note when the checker offers an edit. Rerun on copies of the six legs: every leg's findings are all noise (camera-haiku 14, survey-haiku 17, survey-sonnet 17, typeset-haiku 13, typeset-sonnet 13; command: `scripts/bench-wb-dogfood/check.sh <copy of the leg>`), and on a copy of camera-sonnet with its first run's integer `objdist` and an untyped string constant put back, the A007 and A034 land under OTHER FINDINGS with their edits while the 14 noise findings do not. `rules.md` and the README say what the groups mean. Passed over: special-casing bench-check's messages for the `workbench` package's stand-in records (product code that the handles leaf deletes).

> **Correction and result (session 55, leaf `sm4O4Z`):** the handles landed and the six round 1 files were run through the real checker (the stand-ins and "all six predicted no findings" above). Against their own kits, which declared frames only in comments, each file has four `B003` "has no frame `<F>`" on its `.edge` calls (and `A078` for the stale `workbench` folder copy in the leg folder); the two survey files also meet `A035` at the site fixture's `probe[<name>] ?? <fallback>` (reading a port per declared name never fails). Against the same kits with their frames declared and their ports tagged (now `scripts/bench-wb-dogfood/kits/`), **all six files check with no finding**: the handles, the part `let`s without `pub`, the bare parts and sliders, and the part and declared names in `.in.probe.scout`. The composition checks they did not meet (leaf `3UM9Wl`) would refuse: camera-sonnet's `overflow: .keepLast` into `focusAt: [FocusAt last 1]` (S102), and both camera files' `design.frame.mm` to `stage.frame.mm` edge (S257: two uses of the one shared unit `mm`, which need none). So the six predictions of "none" held for what bench-check judges and are wrong for those two; the rest of the composition waits.

## What did not change, and why

- **The design's shape.** No leg asked for a mechanism the design lacks; every first instinct the pages turned (above) was turned by text already there.
- **The `scale:` and `offset:` lists.** No final file wrote a bare number; the one leg that reached for `scale: 1e-3` was steered off by the snippet.
- **No fan-out list in `to:`.** One `.wire` per input keeps each wire one row of data (`[wb.no-compute]`, `wb show`); the snippet makes the two-wire form obvious.
- **The stand-in handle types**, and the checker's messages about them: the handles leaf replaces both.
- **Frames declared in comments.** Frames parse in the handles leaf; until then each fixture's head comment is the only statement of its frames, and check.sh calls `.frame` findings noise.
- **The fixtures and the tasks.** Not edited in this leaf (a fixture change needs `rehash.sh` and a new round); the next round's changes are under "What could tilt it".

## What could tilt it

- **Stand-in handle noise.** Every run printed 13 to 20 findings that look real (each report's run counts). It cost camera-haiku a trip into the packages and made camera-sonnet blame the wrong line; a real mistake could hide among them. Labeled now, but this round's legs read it unlabeled, so their difficulty scores include it.
- **No workbench check.** check.sh proves only that a file parses; wires, edges, the page and the overflow and delay options are judged by hand and by each leg's own section 13 prediction (all six expect no findings). A leg can be confidently wrong, so the predictions are to be compared with the real check once the handles leaf lands.
- **Frames only in comments.** The tasks state each port's frame in a table and the fixtures in a head comment; no tag says whether a field is a quantity or a point, so the legs could not test point-against-quantity reasoning, and finding 2 is partly that gap. The camera fixtures also leave the first vertex's place relative to the camera unstated, which forced the no-offset guess; the next round's camera fixture should state it (or put both frames' origins at one place), and its `mm` ports should import the `units` package's `mm`, so a leg meets the shared unit (no edge) beside a package frame (an edge).
- **The fixtures make some answers easy to copy** (the README's own note): the camera's rename and loop, the survey's exact fit and the shared slider were shaped to be needed.
- **Condensed reports.** Five reports are the main thread's condensed saves; a leg's exact wording, and a friction it named in passing, may be lost in them.
- **One round, two models, three tasks.** Counts of two or fewer legs are a signal to look, not a ranking.

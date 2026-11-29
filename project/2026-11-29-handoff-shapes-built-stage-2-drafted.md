# Handoff: the shape and its helpers are built, stage 2 is drafted and dogfooded, the deletion is planned

*2026-11-29, end of session 16 (the main thread and every agent ran on Fable; blind legs were Sonnet and Haiku; no Opus). Picks up after [the fork-ruled handoff](2026-11-29-handoff-fork-ruled-and-stage-1.md). This session's commits are `b3ae1b3..` HEAD. Ben opened the session with "Let's continue!" and was otherwise away, so nothing below is his ruling unless it says so.*

## Needs Ben's eyes

1. **A high issue, open: `I9Hcc8`.** A `oneOf` of shape names whose shapes share a key is matched 3^depth times; a chain 14 deep runs the process out of memory. The kit's own teaching snippet escapes only because its two shapes have different keys. A fix is suggested in the issue; it is fail-closed code and was not dispatched (the main thread was at its context line).
2. **Is holding composing?** ([the stage 2 draft](2026-11-29-programs-and-handles-as-values-draft.md), question 1; [its dogfood](2026-11-29-stage2-dogfood-findings.md), "Holding is not running"). The draft says no. The Sequencer legs show the cost: with two instruments held, "the record says who gets what, and nothing can deliver it". The integrator still recommends no, plus designing how a language's outputs depend on what it holds before stage 2 is built. The draft's questions 2 to 5 and 8 to 10 wait with it.
3. **The call form is parked, by the integrator.** Its own bar was a repeat of the Haiku result, and it reversed: of seven legs that nested across two paper dogfoods, five wrote the literal. It is in [the backlog](backlog.md). Say so if you want it built.
4. **Tree or flat (`mfCMDO`)**: every leg with a nested structure wrote a tree whose leaves name declared things once it could ([the stage 1 dogfood](2026-11-29-stage1-dogfood-findings.md)). Recommended: rule the page a tree.
5. **The tree helpers** ([the draft](2026-11-29-tree-helpers-draft.md), two questions): built provisionally, used by all four stage 1 legs. Recommended: keep all three and `atMostOnce`.
6. **Two decisions in the deletion plan**, each a leaf: `WSHyIN` (does the deletion raise `KIT_VERSION`; the plan says not until `compose()` retires) and `7bLHDe` (does it wait for a view to reach its package's image files; the plan says no).
7. **`j1ANbZ` was decided by the integrator**, not brought back: the run refuses a build-time param input that does not build (N017) and answers what it would refuse (`run.refusal`). It costs the load check one build per value an input can send (a 400-step range: about 0.4 s, `node scripts/judge-cost/measure.js --n 20 --warm 5`). The fixer went further than asked: such an input that can only be judged as it applies is now noted and not applied, where it used to throw out of the run call.

## What happened

1. **The review of `752c7d7`** (`7a36f8b`): three defects fixed, docs corrected, three filed (`aMskEQ`, `Tk1SYP`, `chw5oV`).
2. **The recursive shape** (`528e764`, leaf `jA3o7s`): `shapes`, D036, depth per name with the ceiling of 64, `listOf` min, `siteOf` bounds through `oneOf` and names.
3. **The tree helpers**, drafted (`55cc81a`) and built provisionally (`436eaca`, leaf `IPlWVx`): `ctx.nodes`, `at` with a path, `ref(ns, { use })` with B018 and B019.
4. **The stage 2 draft** (`6ae0813`, leaf `hovFva`) and its paper dogfood (`0d0c814`): six legs, all took Programs and handles as values; the draft is revised in a marked block.
5. **The stage 1 dogfood on the built kit** (`dae6e6a`, leaf `7DHAxL`): four legs, all a tree, all clean.
6. **The deletion plan** (`5888b4a`, leaf `lkhMRx`), imported as container `8ShKwD`, 13 leaves; `G6DvDO` now waits on `gZxU8R`.
7. **The host fixes** (`f196518`): `j1ANbZ`, `kyX0WI`, `43varg`, `04M7fS`.
8. **The review of the shape and the helpers** (`b9b352f`): three fixed, eight skipped red probes, issues `I9Hcc8` (high) and `UAXI0o`, two findings noted on `oP67kO`.

## Decisions made by the integrator

- **"Let's continue!" was read as going ahead on the tree's literal**, with the call form moved to the stage 2 draft. Passed over: asking again. Recorded as his reading in the shape draft's Rulings.
- **Depth is counted per shape name** (the shape draft, ruling 7). The review shows its cost: a ring of 20 shapes nests 1,280 deep and overflows the stack (`I9Hcc8`, finding 5). Ben would pick a total bound instead.
- **The helpers were built before a ruling**, so the stage 1 dogfood could test them. Passed over: a paper dogfood first.
- **Every agent was Fable**, not Sonnet, though the standing preference is Sonnet for implementation: each leaf carried a design or a runtime contract. Ben would pick Sonnet for the deletion plan's porting leaves.
- **The three view-check modeling issues (`bT7OZm`, `72sFJb`, `bm7IOu`) were not dispatched**: each is a modeling decision.
- **None of the deletion's leaves was dispatched**: the early ones share files with agents that were running.
- **The stage 2 dogfood's tasks were written by the integrator**; the bench task had two faults (it says "knob" for a param, and asks for a delayed wire into one). The findings say so.

## Review

- **Reviewed independently this session:** `752c7d7`; `528e764` and `436eaca` (leaves labeled). The integrator did not rerun either reviewer's probes; the second reviewer's scripts are in `local/shapes-review` (gitignored).
- **Unreviewed beyond the integrator's read of the main diffs, and first to review next session: `f196518`.** It changes the run's log and apply path (`kit/run/scheduler.js`, `param-wires.js`) and the session's `install`. Known soft spots, from its author: two lines of DOM wiring for the reload recheck have no test and no browser was opened; `shapeOf` may now start a new run where a wire's `fill`, `set` or `dropped` varies with a record alone; `page.js`'s own build check of a param preview and `controlInputProblem` now overlap `run.refusal`.
- **Also unreviewed:** the reviewers' own quick fixes (`7a36f8b`, `b9b352f`), read by the integrator only. The riskiest, by their authors: `callAt` comparing names as the record keys them, and which refusal a nested `oneOf` hands up.
- **Not code, read by the integrator in part:** the stage 2 draft (whole), the deletion plan (its answer, rulings and order, not each leaf), the legs' reports (not their Grammars).
- **Harnesses with no tests:** `scripts/stage2-dogfood`, the `PACKET` and `PROBE_TASK` switches, `scripts/picture-path`, `scripts/judge-cost`.

## Prerelease

`npm run test:prerelease` at `b9b352f`: 21 tests, 21 pass, 66 s. The fast suite is 4,013 tests (4,003 pass, 10 skipped probes) in 20.3 s on an idle machine; it ran near 30 s while agents were working.

## Open

- `rrKBZp` (stage 1): `oP67kO` (revise the helpers: the B019 cascade, nodes of a misfit call, the line of a nested value, own words, B018's order), `VYdMWH` (the helpers draft; waits on Ben), `mfCMDO` (waits on Ben).
- `s7BV0C` (stage 2): `hovFva` waits on Ben's rulings; `4U1HUR` (the build) after it.
- `gZjozD` (stage 3): container `8ShKwD`. Ready with no decision: `dPyMoZ` (teach), `QHBAMY`, `pQ9zce`, `daJRkn` (port), `kKAJop` (freeze).
- Issues new this session: `I9Hcc8` (high), `UAXI0o`, `aMskEQ` (the Grip half), `Tk1SYP`, `chw5oV`. From before: `bT7OZm`, `72sFJb`, `bm7IOu` and the last handoff's list.
- From the stage 1 legs, not filed: a `oneOf` misfit lists four forms and cuts the rest; `min` and `max` give a generic fix line; a key required only below the top of an argument; a string with no minimum length.
- `job orient` still points at `wCaxl0` (the CPU tier decision, on hold by Ben's ruling).

## Next

1. **A fresh reviewer on `f196518`**, given the code, `kit/run/README.md` and `kit/page/host/README.md`, not this summary.
2. **Fix `I9Hcc8`**, finding 1 first, verified against the reviewer's old-kit-against-new comparison (`local/shapes-review/rs-probe4.mjs`).
3. **Ben's rulings** (items 2 to 6 above), then revise the stage 2 draft and detail `4U1HUR`.
4. **`oP67kO`**, the helpers' revision.
5. **The deletion's first five leaves**, which need no ruling: one agent for the docs, then the ports by file ownership.

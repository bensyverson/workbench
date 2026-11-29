# Handoff: Ben's rulings are in, the first deletion cut is made, the holder's outputs are designed and ruled

*2026-11-29, end of session 17 (the main thread on Fable; agents on Fable and Sonnet; blind legs on Sonnet and Haiku; no Opus). Picks up after [the shapes-built handoff](2026-11-29-handoff-shapes-built-stage-2-drafted.md). This session's commits are `c15edb1..bef68aa`, plus this file's. Ben was present and ruled throughout; his words are quoted in the documents each ruling is recorded in.*

## Needs Ben's eyes

1. **Two questions in [the tree helpers draft](2026-11-29-tree-helpers-draft.md)**: whether `ctx.nodes` gives the nodes that fit when part of a call misfits (the builder and the integrator recommend no: it stays empty), and whether a shape entry may carry its own tip (not built).
2. **The nesting bound is counted in shapes, not levels** (`NESTING_CEILING = 512`, [the shape draft](2026-11-29-recursive-shape-draft.md), ruling 9, the integrator's). A count of named levels has no headroom across Grammars. Its price: the heaviest measured Grammar stops near 46 levels of one name, not 64.
3. **A value's size budget** (issue `eFQKDz`, item a): a value that shares one object in many places is still walked as the tree it spells.
4. **A stacked upper view swallows the pointer** (issue `TarsN5`): Grips on a view under a full-size view cannot be reached. A design question for stacks.
5. **The judge's cost doubled** (issue `Viagv7`, item 4): a 400-step range input now adds 0.79 to 0.93 s to every load and reload check, because each value's record is started as well as built (`node scripts/judge-cost/measure.js --n 20 --warm 5`).
6. **The presets chooser** (Ben's feedback, noted on `a8HRUF`): a select in the top bar, ordered simple to complex, with section dividers. Not built; it is stage 5's.

## Ruled this session (each in the document it rules on)

- **The page is a tree** whose leaves name declared things (the spike's ruling 10). **The call form stays parked.** **All three tree helpers are kept**, with `"once"` and `"atMostOnce"`.
- **Holding is not composing** ([the stage 2 draft](2026-11-29-programs-and-handles-as-values-draft.md), Rulings), with the draft's questions 2 to 5 and the `dialect` option as recommended.
- **The holder's outputs** ([the draft](2026-11-29-holder-outputs-draft.md), Rulings 1 to 5): ports with members (`each`, `to`), `.wireEach` with `.leave`, a `declared` output with `record` out of `ctx.programs`, a Page Layout file alone sets no line, and an undelivered `to` member is a warning (this overturns the dogfood revision's error).
- **The deletion** raises no `KIT_VERSION` and keeps nothing for a consumer ("build mode with no consumers"); it does not wait for a view to reach its package's files, which is in [the backlog](backlog.md).
- **Parked in the backlog**: declared invariants and proofs about a Program (Ben's question on formal verification; four steps, each with what un-parks it).

## What happened

1. **The deletion's first six leaves** (container `8ShKwD`): the pages teach views only (`c15edb1`); the Draw-era trial harnesses are frozen (`ef00520`, 86 tests retired); tests not about pictures are off Draw (`63f58f7`); `examples/lens` is a render view and `examples/survey` is new (`c5d994b`); **the first cut** deletes the page's canvas, pointer and navigator (`aaa2f8e`).
2. **The review of `f196518`** (`55dc6b8`): two bugs fixed; its findings fixed in `a08c57c` (issue `8hm9AK`), which also verified the reviewer's fixes and widened one.
3. **`I9Hcc8`** (the 3^depth matcher), `UAXI0o` and the helpers' revision `oP67kO` (`cd5ba90`).
4. **The holder outputs draft** (`8f5897b`) and its paper dogfood, six legs (`f50b49d`).
5. **The host's Why log** scrolls in its own box (`ec3cb67`), from Ben's use of the lens page.

## Decisions made by the integrator

- **A total nesting bound** beside the per-name ceiling; the builder chose its unit (item 2 above). Passed over: per-name counting alone, which let a ring of shapes overflow the stack.
- **A failed rebuild restores a build-time param** (`8hm9AK`, finding 3), so no value is in `$` under a build made without it. Passed over: leaving it set and documenting it.
- **The order of logging deciding a future-stamped edit is documented**, not changed. Ben would change it if a host must be free to log out of stamp order.
- **Leaf `daJRkn` and `E2Ro1W` were each closed over one criterion**: the browser check by hand (Ben then did it: "The lens workbench worked", "The rover worked perfectly"), and the sweep still listing `examples.test.js` for two lines that assert `pointerSeam` is absent.
- **The layer filter stays** in `session.js`, `controls.js` and `grip-desk.js` until `kit/compose` stops building layers (the cut agent's deviation, accepted; now tested).
- **Models**: Sonnet for the docs leaf, the two ports and the freeze; Fable for reviews, fixes in fail-closed code, the examples, the cut and the designs.

## Review

- **Reviewed independently this session:** `f196518` (leaves labeled) and `aaa2f8e` (`E2Ro1W` labeled; "nothing serious", the run's output byte-identical to the parent's on four examples).
- **Unreviewed, and first next session:**
  - **`cd5ba90`**: the new matcher memo in `kit/define/shapes.js`, fail-closed. Its author compared it with the old matcher (memo off) over 76,170 generated values with no difference and killed 8 of 8 mutants, but nobody else has read it. The scripts are in `local/shapes-review` (gitignored; `rs-verify.sh`, `rs-compare.mjs`, `rs-mutants.mjs`).
  - **`a08c57c`**: the run's apply path again (a rebuild as a trial and a commit; `kit/run/scheduler.js`, `param-wires.js`, `session.setParam`). Its author's sweep is `kit/run/test/param-judge-sweep.test.js`.
  - **`bef68aa`** and **`55dc6b8`**: reviewers' own quick fixes, read by the integrator only.
- **Read by the integrator in part:** the ports commit (`63f58f7`: the fixtures and a sample of the tests, not all 30 files); the cut (`aaa2f8e`: its shape and key files, then the reviewer).
- **One repair at integration:** a reviewer's edit had pasted the head of `kit/run/README.md` into a table row twice; removed. Long single-line rows in that file are a hazard for an agent's edit: check `grep -c '^## API' kit/run/README.md` prints 1.

## Prerelease

`npm run test:prerelease` at `bef68aa`: 24 tests, 24 pass, 68 s. The fast suite is 3,966 tests (3,962 pass, 4 skipped probes) in 26 s on an idle machine, up from 20 s; it ran 38 to 53 s while agents worked. The slowest tests are the view judge's (4.7 s and 3.9 s), which the doubled judge cost made slower: the 30 s budget is close.

## Open

- **Stage 2** (`s7BV0C`): `4U1HUR`, the build, can be detailed now. First revise the stage 2 draft's own "The draft API" in place (it still shows `record` and a port as text), so one cut gives a blind leg the whole API (`scripts/holder-dogfood/cut.sh`).
- **Stage 3** (`gZjozD`): the next cut is `62chBm` (draw lists, layers and the pointer input out of `kit/run` and `kit/compose`), then the leaves after it in `8ShKwD`.
- **Issues new this session:** `TarsN5` (views), `eFQKDz` (shapes and helpers), `Viagv7` (run and host leftovers; item 5 is U018's stale fix, item 6 four stale READMEs). From before: `bT7OZm`, `72sFJb`, `bm7IOu`, `aMskEQ`, `Tk1SYP`, `chw5oV`, `nKloJ9` (now with the blind check's note on Control kinds).
- **A worktree the harness still locks:** `.claude/worktrees/agent-acd97a6304bfd0803` (the dogfood's, integrated in `f50b49d`). Remove it and its branch once the lock is gone.
- **A `rule:` entry in `project/gotchas.md`**: a subagent that may neither commit nor stash cannot sync once main touches a file it changed.
- `job orient` still points at `wCaxl0` (the CPU tier decision, on hold by Ben's ruling).

## Next

1. **Fresh reviewers on `cd5ba90` and `a08c57c`**, each given the code and the module's README, not this summary.
2. **Detail and split `4U1HUR`** from the two drafts' rulings, after revising the stage 2 API section; dogfood on the built kit with a leg that is not a workbench.
3. **`62chBm`**, the second cut, with a review after it (a deletion).
4. **The two helper questions** (item 1 above), then `Viagv7` and `TarsN5` by file ownership.

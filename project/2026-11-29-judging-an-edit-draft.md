# Judging an edit before it is made: a design draft

*2026-11-29, designer "judge-draft". A draft: nothing here is built, and no product file or test was changed. It is a partial draft, cut short by the session's budget: "What I did not verify" lists exactly where it stops, and one prototype result is red and unexplained (row P7).*

One design for how a run answers "would this edit be taken?" before the edit is made. It covers four open items: issue `Viagv7` item 3 (the view judge answers null where the event answers N017), the verifier's note on `Viagv7` and the skipped probe "verify4-B" (a wired Control's commit behind a waiting input reaches the editor's write), `Viagv7` item 4 (the judge's cost), and the split of `kit/run/scheduler.js` (913 lines).

It relies on: commits `a08c57c` (a rebuild is a trial and a commit) and `cc416e0` (the third review's six fixes, `startMark`); issues `8hm9AK` and `17VQjR` and their reviews; kit/run's README (the `run.refusal` and `run.input` rows, the N010 and N017 rows, "Rebuilds land between instants"); the integrator's decision of 2026-11-29 on `8hm9AK` finding 4 (an edit is judged as it is logged, so a host can be told before it writes back).

## The contract any design keeps

Quoted from the reviews. Each option below is shown against these five.

- **C1.** A value is never in `$` (or visible to any part, wire, snapshot or the host) under a build made without it, at any instant.
- **C2.** Replay equals live: replaying a run's own input log gives the same states, notes and log, and never throws. A failed trial leaves no trace, and asking a question leaves no trace.
- **C3.** A successful trial commits exactly what was tried.
- **C4.** The guard does not over-block.
- **C5.** The host never writes back, commits to the editor, or reports as applied a value the run refused, and never reports as refused a value the run took.

## The recommendation

1. **The question means one thing: "if this input were put in force now, would the run take it?", and the judge only ever answers on a settled run.** A run is *settled* for an at-once input when no logged input stamped at or before the at-once stamp waits, and no instant comes before that stamp. The question and the truth differ today only when the run is not settled (rows T2, T4, T5, H2, H3).
2. **The run settles itself where it can.** `run.step()` ends by applying the inputs stamped at its own instant (the param wires' inputs it just made), as `runUntil` already does. `run.inputNow` applies what is logged before its stamp, then judges, then logs. So a call that puts an input in force is always judged under the state it applies under, and is refused by its throw.
3. **A question asked of an unsettled run answers on a fork.** The run takes what a checkpoint takes, moves itself to the at-once stamp through the one apply path, asks, and restores, as a rewind restores, leaving the log alone. No second apply path is written. This is the part I am least sure of: see row P7 and question 1.
4. **One judge, in kit/run, in its own module.** `run.refusal(entry)` stays the one question; `insert`'s `dry` flag goes. The page's own build call in its `PREVIEW.CHECK` branch is deleted; `session.viewJudge` and `page.preview` ask `run.refusal` and nothing else. `page.setParam`'s read of the run's note stays, for the one case the run still cannot judge at logging (a run made from a log with entries ahead).
5. **Cost: fix what is not the judge first.** A quarter of the load-time cost is not the run at all: the page parses the Program's text once per commit question (`writeProblem`). Keep that answer while the part's record and text stand: measured, 62 ms to 3 ms a check. Then take the reload's recheck off the commit path (sliced and cancellable, as a `runs` tile's sweep is). Not bisection, not a cross-reload cache, not a lazy-only judge.
6. **Split scheduler.js along five seams**, in an order that keeps every commit green, before the judge changes: the log, the next-instant scan, the param judge, the rebuild, and the run's API.
7. **`scripts/judge-cost/measure.js` does not run at HEAD** and is repaired on the host tests' fountain fixture as part of the cost leaf.

> **Correction (2026-11-29, leaf `YtEAOT`): recommendation 2 has a hole as written.** "`run.inputNow` applies what is logged before its stamp, then judges, then logs" breaks C2 when the judge refuses: the run has already moved. See "Row P7, read" below the probe table.

## What the kit does today

Every row was run on this worktree at `554f3ae`, Node 26.13.1, an Apple silicon laptop under load (load average 8 to 19 during the runs). The probes are throwaway scripts in the session's scratchpad, named in "The probes" below; `$W` is the worktree, `$S` the scratchpad.

| # | What | Result | Command |
|---|---|---|---|
| T1 | Nothing waits: the question against the call, for a value that builds and does not start (13 rows), one that does not build (7), one that is taken (9) | agree: N017 and a throw, N017 and a throw, null and taken | `node $S/judge-run.mjs $W quiet` |
| T2 | After `run.step()` in a run with a param wire into the part, the wire's input stamped at that instant waits (`$` still holds the old value). Question, then `inputNow`, for 13 and 7 rows | **differ**: the question answers null; the call logs the input and notes N017 | `node $S/judge-run.mjs $W step` |
| T3 | The same, after `run.advance(run.T)` | agree. `run.T`, `run.jumps`, the hashes and the log are unchanged by that call; only the waiting input applies | same |
| T4 | A host's input of the part stamped inside the at-once millisecond waits (`run.input` with `T: 0.501` at `run.T` 1/2) | **differ**, as T2 | `node $S/judge-run.mjs $W window` |
| T5 | A run made from a log, before its first move, an input stamped 0 waiting | **differ**, as T2 | `node $S/judge-run.mjs $W log` |
| T6 | An unstamped `run.input` waits at the next instant, after the at-once stamp | agree: it is not before the edit | `node $S/judge-run.mjs $W window` |
| T7 | Four questions in each of those states leave the run unchanged (record, params, state, key, revision, notes, next instant, jumps), and a replay afterward is ok | unchanged in all three; behind a waiting input the question calls the host's build 0 times | `node $S/judge-run.mjs $W trace` |
| T8 | Which public call leaves an input stamped by `run.T` waiting: a seeded walk, 300 walks of 20 calls | `step`: 458 of 982 calls. `runUntil`, `rewind`, `inputNow`, `input`: 0, except in a run that has not yet made its instant at 0 (33 of 997 future-stamped inputs, 13 refused calls) | `node $S/judge-run.mjs $W walk` |
| T9 | A seeded walk with a question after every call, the call itself made on a twin run built by the same calls: 400 walks, 9,600 questions | 379 questions answered "taken" where the call logged the input and did not apply it; 0 the other way (no over-block); 0 traces; replay, restart and rewind equal in all 400 | `node $S/judge-proto.mjs $S/judge-kit 400` with `JUDGE_MODE` unset (the copy with every switch off is today's code) |
| H1 | Host, nothing waiting: `session.viewJudge` then `viewEvent`, and a wired Control's commit, for 11 voices (does not start), 7 (does not build), 5 (taken) | agree in all six | `node $S/judge-host.mjs $W` |
| H2 | Host, `cutoff = 450` waiting at the at-once stamp: `viewJudge` then `viewEvent` for 11 and 7 voices | **differ**: the judge answers taken, the event N017 (`Viagv7` item 3) | same |
| H3 | Host, the same waiting input: a wired Control's commit of 11 voices | **committed to the editor**, where the run sent the value answers N017 (verify4-B). 7 voices is not committed: the page's own build call catches a value that does not build, and cannot catch one that does not start | same |
| M1 | `node scripts/judge-cost/measure.js --n 20 --warm 5` at HEAD | **throws**: the trial's particles package no longer loads (K011: D001 `colors`, D025 a Draw seam), since the Draw cut (`907449e`) | the command itself |
| M2 | The same tool on the tree at `a08c57c` (`git archive a08c57c`, extracted to scratch) | range row: 292.8 ms run-time arm, 1253.3 ms build-time arm, adds 960.5 ms, 400 builds, 2.40 ms a build. Number row adds 6.3 ms over 3 builds, button 2.9 ms over 1. Reload: 14.8 ms, of which the check 11.7 ms. Higher than the 0.79 to 0.93 s on record; the machine's load reached 18.8 | `node scripts/judge-cost/measure.js --n 20 --warm 5` in that tree |
| M3 | Where M2's check goes, from V8's sampling profiler, inclusive, 6 checks (the profiler inflates wall time about 1.7 times; read the shares) | of 1979 ms in `judgeParam`: `run.refusal` 1470 (74%), of which the start (`trialBuild`) 766, nearly all `compilePart` (738), and the host's build about 695; **`writeProblem` 505 (26%)**, the page parsing the Program's text. The plan (`replan`), the key and init are under 1% each | `node $S/judge-prof.mjs $S/judge-a08 trial --checks 6` |
| M4 | The same measurement at HEAD on the host tests' fountain (a Program with no Kernels) | 49.1 ms run-time arm, 125.7 ms build-time arm, adds 76.6 ms over 400 builds (0.19 ms a value), of which 68.0 ms is inside the host's build and 8.6 ms is everything else, the start included | `node $S/judge-cost.mjs $W --n 20 --warm 5` |
| M5 | Where M4 goes (profiler, 20 checks) | build-time arm: `run.refusal` 221 ms (the host's build about 190, `trialBuild` 25: `compilePart` 11, `partKey` 9, `runInit` 2, the plan 1), `writeProblem` 171. Run-time arm: `writeProblem` 93 of 98; `run.refusal` 3 | `node $S/judge-prof.mjs $W fountain --checks 20`, and with `--param rate` |
| M6 | One value's cost at the run, by the Program's Kernel count (0, 2, 8), 400 values, median of 9 | built and started: 0.106, 0.316, 0.726 ms; of which the host's build 0.091, 0.209, 0.411; so the start 0.015, 0.108, 0.315. Asked again (kept): 0.0006 ms | `node $S/judge-run.mjs $W cost` |

**Reading the cost rows.** The cost is per distinct value, per load and per reload, and it is three things, not one: (a) the host's build, which is the Program run again (0.09 to about 1 ms, by the Program); (b) the start, which is almost entirely `compilePart` lowering the record's Kernels again (0.015 ms with none, about 1.2 ms on the trial's particles); (c) the page's `writeProblem`, 1,600 parses of the text per check of a 400-step range (a commit question per value on each of four frames), which no one had named, and which is the whole of the "0.25 s such a range input already costs with no build" in the tool's README. The plan and the keying are noise. M2 and M4 differ by ten times because the fixtures differ (Kernels, Program size), not because HEAD is faster: **I have no HEAD figure on a package with Kernels through the host**, since none of `examples/` has one.

## What the question means behind a waiting input

| Option | C1 to C5 | The three callers | A person dragging |
|---|---|---|---|
| **A. Settle, and fork the question (recommended, with the doubt in P7).** The mover settles (`step`, `inputNow`); an unsettled question runs on a checkpoint and is put back | C1, C3 kept (one apply path). C2: prototype walk clean (P3, P4), one prerelease leg red (P7). C4, C5: prototype rows agree in every state (P2, P5) | all three ask `run.refusal` and get the truth; none handles a third answer | never meets it: the host logs through `inputNow`, and Step settles |
| B. Settle, and answer "pending" as a third answer | C2 trivially. C5 only if every caller handles it | `viewJudge` must pass it (item 3 stays open by decision); `PREVIEW.CHECK` must move the run and ask again, or refuse | the same as A |
| C. Refuse to commit behind a waiting input | breaks C4: `apply-verify-4.test.js`'s "a wired Control's commit of a value the run takes behind a waiting input … is committed" goes red | simple | a commit after Step on a wired patch is dropped with H012 |
| D. Today, documented | breaks C5 in H3 | as now | a refused value reaches the text after Step with a param wire |
| E. Project the waiting inputs onto a copy of the part | a second apply path: the disease this draft is for | | |

**Can a trial of a trial leave a trace?** Yes, in what a rewind does not restore: the log (a param wire's feed inserts during a forked instant), the checkpoints list, `run.T`, `jumps`, the scan position, the kept trials (`trials`, read once) and the kept answers (`judged`, keyed by the part's params object, which the fork replaces). The prototype saves and restores the first five, bumps `changes` so no kept trial outlives the fork, and lets the kept answers thrash (P6). A host `build` that is not a function of its arguments would also show; the contract already forbids it.

**What the prototype showed** (the scratch copy `$S/judge-kit`, patched behind `JUDGE_MODE` switches `step`, `settle`, `fork`, `nocheck`, `memo`; the patch is in "The probes"):

| # | What | Result | Command |
|---|---|---|---|
| P1 | kit/run and kit/page fast tests in the copy, switches off | 764 tests, 3 fail, all three for folders the copy lacks | `sh $S/judge-suite.sh off ""` |
| P2 | The same with `step,settle,fork,nocheck` | 6 more fail, each a pin of the mechanism being replaced: `param-wire.test.js:175` (after `step()` the consumer's state is not yet rebuilt), `param-build-review.test.js:286` (the question and the call agree it is logged), host "review 3-10", "review 6" and "17VQjR D" (they assert the run's note; the value is now refused by a throw before it is logged, still never committed), `control-commit.test.js:62` (a stub build that returns null for a run-time param) | `sh $S/judge-suite.sh all "step,settle,fork,nocheck"` |
| P3 | T9's walk, with `step,settle,fork` | 402 questions asked behind a waiting input; 0 disagreements either way; 0 traces; replay, restart and rewind equal in all 400. The walks' digest equals the digest with `step,settle` alone, so the forked questions changed nothing | `sh $S/judge-modes.sh judge-proto.mjs 400` |
| P4 | `step` alone against today, on walks that send only values the run takes | the digest of every walk's log, hashes, notes, params and state is identical: an eager `step()` is invisible to a replay | `JUDGE_VALUES=good JUDGE_MODE=step node $S/judge-proto.mjs $S/judge-kit 400`, and with `JUDGE_MODE=` |
| P5 | H1 to H3 with all switches | all twelve rows agree; verify4-B's value is not committed; the question leaves no trace | `JUDGE_MODE=step,settle,fork,nocheck node $S/judge-host.mjs $S/judge-kit` |
| P6 | A forked question's cost, 800 questions behind a waiting input | 0.10 ms a question behind a run-time edit, 0.19 ms behind a build-time one, against 0.05 ms unforked; every question builds again (800 and 1,599 host builds for 400 values), since the kept answers do not survive the restore | `JUDGE_MODE=step,settle,fork node $S/judge-forkcost.mjs $S/judge-kit` |
| **P7** | `kit/run/prerelease/param-judge.prerelease.js` in the copy | switches off: 3 of 3. With `step,settle,fork`: **the "600 walks, frame" leg fails**; tick and alone pass. **I did not read the failure**: the session ended there. It is either a real hole in the prototype on display frames (the likeliest place: `settle` and a frame part waiting on a frame not yet logged) or the walk asserting today's "logged, then judged" outcome | `sh $S/judge-prerelease.sh "step,settle,fork"` |

P7 means option A is not shown sound on display runs. Until it is read, treat B as the fallback: it needs no fork, and `step` plus `settle` alone already remove every case a person can reach.

> **Row P7, read (2026-11-29, leaf `YtEAOT`): it is a real hole, not a pin, and B as drafted has it too, since B also settles.** The failure is frame seed 1196, call 17: N005, "the replay's build events differ from the record's". A refused `inputNow` had already run `settle`, whose last branch applies the inputs stamped at the at-once stamp `S` ahead of an instant at `S` that then never runs, leaving `run.T` before `S`. The fork itself is not what fails.
>
> Reproduced on the scheduler at `c93a0e8` with the patch in "The probes" ported to it (the port also drops wires added since the snapshot, which port families need). `greenhouse` is from `kit/run/test/param-judge-walk.js`: `createRun` it, `runUntil(0.1)`, `input` a frame at 0.101, `input` `vent.$.gain = 3` at 0.101, then `inputNow` `vent.$.bore = 7`. It throws N017, and then `run.seconds` is 0.1 and `$.gain` is 3, while a replay of `run.record()` has 1 (`replay` still answers ok: it does not compare params; with a rebuild input in place of the gain it answers N005). With `greenhouse("tick")` and no frame, the refused call instead moves `run.T` to 0.101 and applies the gain: replay-equal, but a failed call left a trace. Switches off, both calls are taken.
>
> A repair was tried in a scratch copy only, and is **not ruled**: `inputNow` asks the judge on the fork first and settles only when the answer is "taken". The reproduction is then clean, and the three prerelease legs pass (600 walks each) once one oracle line is corrected: the walk counts the restarted run's notes against what the live run had noted, so an identical edit still waiting at the same stamp is counted as the new one's (seed 1536, call 9). It must count against a restarted run without the edit. Nothing else was tried against the repair: no port families, taps, open slowdown note, or the T9 and H walks.

## One judge

Today the answer is assembled in three places: `run.refusal` (the log's check run dry), the page's own `build(...)` call after it in `preview`'s `PREVIEW.CHECK` branch (`kit/page/page.js`, the two lines under "behind a waiting input of the part the run judges only as the input applies"), and `page.setParam`'s read of the run's note after the fact.

- **Where it lives:** kit/run, a module of its own (`param-judge.js`, below), one function that takes an entry and a log position and returns a refusal or null. `insert` calls it and throws; `run.refusal` calls it and returns. It always runs on a settled run.
- **What each caller asks:** `session.viewJudge` (through `paramProblem`) and `page.preview` with `PREVIEW.CHECK` ask `run.refusal({ kind: "param", part, name, value })`. A sender that logs (`session.setParam`, a part-local Control, a Grip) calls `page.setParam`, whose throw is now the answer in every live case.
- **Deleted:** the page's own build call and its "no record" message in the `CHECK` branch; `insert`'s `dry` parameter; `judgedBuild`'s place in the scheduler (it moves into the judge with its two maps).
- **Kept, and why:** `page.setParam`'s note read. A run made from a log with entries ahead of `run.T` (the host's "Open" on a failed test) can still hold a wire's input at the at-once stamp behind an instant not yet run; there the edit applies after that instant and can only be noted.
- **Changes an expectation:** `control-commit.test.js:62` pins that a wired Control's commit on a *run-time* param is refused when the host's build returns null. The run asks the build only for a param build-time code reads, so under one judge that commit goes through. The test's host is a stub; I did not find a real host whose build depends on a param the record does not list in `reads`, and did not check a glue's rebuild.

Serves, beyond the founding examples: a table whose row count and a synth whose voice count are read at build time (the fixtures every probe here uses).

## The cost

Expected figures are for a 400-step range on a build-time param, from M2 to M6.

| Option | Expected | Costs in correctness | Verdict |
|---|---|---|---|
| Keep `writeProblem`'s answer per part and target while the part's record and text are the same objects | measured in the copy: run-time arm 62.4 to 2.7 ms, build-time arm 150.8 to 92.2 ms (`JUDGE_MODE=memo node $S/judge-cost.mjs $S/judge-kit --n 20 --warm 5`); on the trial's package, about 0.29 s of 1.25 s. Suite in the copy unchanged (`sh $S/judge-suite.sh memo "memo"`) | none | **do it first** |
| Run the reload's recheck off the commit path: sliced, cancellable, findings listed when it ends | felt cost of a write-back falls to the build alone (about 3 of 15 ms on the render fixture, M2); total work unchanged | W findings arrive a moment after the text; a stale check must be cancelled when the next text lands | **do it** |
| Judge lazily: only the value about to be sent | load cost 0 | the load-time lint (W009) no longer finds a refused value in a range; the event path still refuses it, so C5 holds | no, unless Ben values load time over the lint (question 3) |
| Bisect a range the declaration says is monotone | about 18 builds for 400 | no declaration says so today, and the fixtures refute it: 7 voices do not build, 13 rows do not start, each a hole inside a range that otherwise builds | **no** |
| Cache across reloads by content key | all builds saved when the text is the same; **none** after a write-back, which changes the text, the case that matters | fail-closed code for a low hit rate. The key cannot be the record in force: two texts can build the same record at today's params and differ at others | **no** |
| Start only when the build's answer depends on it | cannot be known: lowering, the clock, the plan and init can each fail on a value | | no |
| Key before compiling in `trialBuild`, so a record with the key in force compiles nothing | small: a build-time edit usually changes the key | none | fold into the split if free |
| Keep each Kernel's lowering by its text | would remove most of the start (M3: `compilePart` is the start) where a value does not change Kernel text | must never share a compiled part's closures: they hold the part's Kernel globals | **not verified**; a spike, not a leaf |

**The invariant a kept answer must satisfy,** in one sentence: *a kept answer may be read only while everything the computation read is the same object or the same value as when it was computed, and each such thing is named in the key or in a mark that a test moves.* For `judged` that is the part's params and record (identity), the part's stream and the run's revision for a started answer (`startMark`), and no input logged since. The verifier found the revision half of `startMark` had no red test until `apply-verify-4.test.js` "verify4 3"; the `writeProblem` memo's two halves (record, text) each need one.

## Seams for the build

`kit/run/scheduler.js` holds five things. The split, each module with what it owns:

| Module | Owns | Takes from the scheduler today |
|---|---|---|
| `input-log.js` | the ordered log and the cursor: `insert`'s placement and its plain-Error refusals, the per-kind checks that need no part state (N009, N011, N013, N016, `checkedIn`, `checkedControl`) | `insert` without the param judge |
| `next-instant.js` | `nextInstant`, the scan memo, `demandMark`, `reachesDemand` | lines 164 to 225 |
| `param-judge.js` | `recordsAt`, `paramMisfit`, `paramBuild`, `unstarted`, `paramProblem`, `nothingBefore`, `judgedBuild`, `startMark`, the `trials` and `judged` maps, `JUDGED_MAX` | lines 237 to 259 and 337 to 490 |
| `rebuild.js` | `trialBuild`, `rebuild`, the `Started` type | lines 536 to 602 |
| `scheduler.js` | `createRun`'s setup, `applyInputs`, `instant`, `upcoming`, `advance`, checkpoints, rewind and the `run` object | the rest, about 450 lines |

Each module is a `create…(deps)` factory over the state it needs, as `createDelivery`, `createParamFeed` and `createPlanner` already are. The shared mutable state (`cursor`, `changes`, `revision`, `now`, `at`) is the hard part: pass it as one small object the scheduler owns, not as closures over `let`s.

**Order that keeps every commit green** (each step is a move with no behavior change; the gate after each is `npm test` and `npm run typecheck`, and `kit/run/prerelease/param-judge.prerelease.js` after steps 3 and 4):

1. `rebuild.js`: `trialBuild` first (it is already pure in its arguments), then `rebuild`.
2. `next-instant.js`.
3. `param-judge.js`, with `insert` still calling `paramProblem` by the same signature.
4. `input-log.js`.
5. Only then the judge's behavior change (the leaves below).

**The contract to quote in the refactor's brief:** C1 to C5 above; no test changes; no export added to `kit/run/index.js`; no module imports a Node built-in; every moved function keeps its doc comment; scheduler.js ends under 500 lines.

```yaml
tasks:
  - title: Split kit/run/scheduler.js into the log, the next-instant scan, the param judge and the rebuild
    desc: |
      A move with no behavior change, in the four steps of the draft's "Seams for the build", one commit each.
      Tier: Sonnet. It is a mechanical refactor against a quoted contract with a strong suite.
      Reviewer: mutate one kept-answer condition in each moved cache (drop the stream from startMark, the record
      identity from judged) and see a test go red; diff the public members of the run before and after.
    criteria:
      - npm test and npm run typecheck pass after each of the four commits, with no test file changed
      - kit/run/prerelease/param-judge.prerelease.js passes after the param-judge and input-log commits
      - scheduler.js is under 500 lines and no new name is exported from kit/run/index.js
      - kit/run/README.md names the new modules where it names scheduler.js
  - title: Keep the page's writeProblem answer while the part's record and text stand, and repair scripts/judge-cost
    desc: |
      Tier: Sonnet. Red tests first: one that counts parses across a check, and one per half of the invariant
      (a new record, a new text) that must give a fresh answer. Port measure.js to the host tests' fountain fixture
      and rewrite the README's records; say in it that the two fixtures are not comparable.
      Reviewer: install a text in place (session.install) that changes a target from a literal to an expression
      and check the Grip is disabled at once.
    criteria:
      - a 400-step range input on a run-time param costs under a tenth of what it does at 554f3ae, by the repaired tool
      - node scripts/judge-cost/measure.js --n 20 --warm 5 runs at HEAD
      - each half of the kept answer's invariant has a test that goes red when that half is dropped
  - title: Settle the run before it judges: run.step applies its instant's own inputs, run.inputNow applies what is logged before its stamp
    desc: |
      Tier: Opus to write (it changes when an input is judged, and the display-frame case is unread: the draft's
      row P7), Sonnet cannot be the reviewer. Red tests: the draft's rows T2, T4 and H2 as tests. Six tests change
      expectation; the draft's row P2 names each and why.
      Reviewer: read P7's failure first. Then try a display run with a frame part waiting on a frame not yet
      logged, a tick finer than 1 ms, an instant due exactly at the at-once stamp, and a run made from a log with a
      wire's input at that stamp.
    criteria:
      - the frame leg of kit/run/prerelease/param-judge.prerelease.js passes, or its assertion is shown to pin the old mechanism
      - after run.step(), run.params shows every input stamped by run.T, and a replay of the log is equal
      - a seeded walk finds no at-once edit that inputNow logs and then does not apply, in a run not made from a log
    blocked_by: [1]
  - title: One judge: run.refusal answers for the state the edit applies under, and the page's own build check goes
    desc: |
      After Ben rules on question 1 (fork or pending). Tier: Opus. Unskips "verify4-B".
      Reviewer: hunt for a trace of a forked question (the log, checkpoints, run.T, jumps, a kept trial committed
      after a fork, Kernel globals, a slowdown note rewritten in place), and for over-blocking after a refusal.
    criteria:
      - "verify4-B" in kit/page/host/test/apply-verify-4.test.js is unskipped and green
      - session.viewJudge and session.viewEvent agree on every row of the draft's H table
      - a walk of at least 9,600 questions shows no question that changes the run and none that disagrees with the call
      - kit/page/page.js calls the host's build only to build an argument's preview
    blocked_by: [3]
  - title: Run the reload's render check off the commit path
    desc: |
      Tier: Sonnet. Sliced and cancellable as sweepRuns is; the newest text's check wins.
      Reviewer: two write-backs in quick succession must never list the first text's findings.
    criteria:
      - a write-back's time to the next frame does not include the render check, by the repaired judge-cost tool
      - a check overtaken by a newer text lists nothing
```

## What I did not verify

- **P7: why the frame leg of the prerelease sweep fails under the prototype.** Not read. This is the first thing to do.
- No HEAD cost figure on a package with Kernels through the host. M6 (run level) and M2/M3 (an older tree) bracket it.
- The fork's trace on a display run, on a run with taps, and with a slowdown note open. The walk covers ticks, one frame part, a wire and no wire.
- A real implementation of the fork that keeps its answers (P6 shows the thrash).
- The Kernel-lowering cache, and whether kit/lower already keeps one.
- `control-commit.test.js:62` against a glue's rebuild: whether any real host's build refuses a value of a param the record does not list as read at build time.
- A Grip's release on a build-time param: no fixture has one (the verifier's note stands).
- Whether eager `step()` changes what a paused page shows in a way anyone minds: after Step, a consumer a wire rebuilds shows its restarted state at once, not at the next step. P4 shows it is invisible to a replay; nothing here looked at a page.
- The sliced reload check: designed by analogy to `sweepRuns`, not prototyped.
- The scheduler split: the seams are from reading; no move was tried.
- M2's figure (960 ms added) is above the 790 to 930 ms on record; I ran it once, under load, and did not reconcile the two beyond that.

## The probes

All in the scratchpad `/private/tmp/claude-501/-Users-ben-git-workbench/be804955-0a72-41fa-bd81-4f42219b982f/scratchpad/`, which a cleanup can clear. **Their text is not copied here** (the brief asked for it; the session ended first): `judge-run.mjs` (T rows, M6), `judge-host.mjs` (H rows), `judge-cost.mjs` (M4, a port of `measure.js` to the fountain), `judge-prof.mjs` (M3, M5), `judge-proto.mjs` (T9, P3, P4), `judge-forkcost.mjs` (P6), `judge-suite.sh`, `judge-modes.sh`, `judge-prerelease.sh`, and `judge-kit/` (a copy of `kit/` with the prototype; `judge-out/scheduler.orig.js` and `page.orig.js` are the files before it). `judge-a08/` is the tree at `a08c57c`.

The prototype's three functions, as patched into the copy's `scheduler.js`, since they are the design:

```js
// step(): after instant(T)
function settleDue() {
  while (at.lastT && cursor < inputs.length && cmp(inputs[cursor].T, at.lastT) <= 0) { const e = inputs[cursor]; applyInputs(e.T, null); at.floor = e.T; }
}
// inputNow(): before insert(entry, false, true). Every logged input stamped by S that comes before the entry applied,
// every instant before S run, the instant at S itself not run (the entry applies inside it, before its steps).
function settle(S) {
  for (;;) {
    const T = nextInstant();
    const e = inputs[cursor];
    if (e && cmp(e.T, S) <= 0 && (!T || cmp(e.T, T) < 0)) { applyInputs(e.T, null); at.floor = e.T; if (cmp(now, e.T) < 0) now = e.T; continue; }
    if (T && cmp(T, S) < 0) { instant(T); continue; }
    if (T && cmp(T, S) === 0) applyInputs(S, S);
    return;
  }
}
// refusal(): when an at-once param question finds an input stamped by S waiting, or an instant before S.
// snapshotNow() is checkpoint()'s object, not pushed; restoreTo(cp) is rewind's restore with the log left alone.
function peek(S, fn) {
  const cp = snapshotNow();
  const saved = { now, jumps, inputs: [...inputs], checkpoints: checkpoints.length };
  try { settle(S); return fn(); } finally {
    restoreTo(cp);
    inputs.length = 0; inputs.push(...saved.inputs);
    checkpoints.length = saved.checkpoints;
    now = saved.now; jumps = saved.jumps; scan = { pos: 0, mark: "" };
    changes++;
  }
}
```

## Questions for Ben

1. **Behind a waiting input, should the question fork the run to answer exactly, or answer "pending"?** I recommend the fork (option A), *if* P7 turns out to be a pin and not a hole: every caller then asks one question with one meaning. Pick "pending" (option B) if a rewind-shaped trial inside a question is more machinery than the case deserves: after `step` and `inputNow` settle, only a script that logs into the at-once millisecond, or a run made from a log, can reach it.
2. **May `run.step()` apply its instant's own inputs before it returns?** I recommend yes: `runUntil` already does, the README says `run.params` shows every input applied up to `run.T`, and a replay cannot tell (P4). Pick no if a paused Step should show the stepped state before a wire's rebuild restarts the consumer; then `kit/page` settles after Step instead, and `run.step` stays the one call that leaves the run unsettled.
3. **Is the load-time lint worth its builds?** W009 by building costs a build and a start per value of every range input, at every load and reload. I recommend keeping it and making the reload's check asynchronous. Pick the lazy judge if a view author finding a refused value only when it is dragged to is acceptable: C5 holds either way, since the event path refuses it.
4. **Should a future-stamped edit stop being built as it is logged?** With at-once edits exact, the at-logging trial for a stamp ahead (`nothingBefore`'s instant and frame clauses, the `changes` mark, the kept trial) serves only scripts, and it is where `a08c57c`'s sweep found two holes. Judging those only as they apply would delete it and make `8hm9AK` finding 4's order-dependence go away; it reverses the integrator's decision of 2026-11-29, whose reason (a host must be told before it writes back) the at-once path now meets. I recommend it, as a later leaf. Pick otherwise if a headless script should get a throw, not a note, from `run.input` with a stamp ahead.
5. **Should the page's own build check go, given `control-commit.test.js:62`?** I recommend yes, once someone has checked a glue's rebuild (not verified).

## Rulings

**Ben, 2026-11-29, session 20.** Asked every open question with the integrator's recommendation: "Yes to all recommendations". So: (1) fork the question, **on the condition the recommendation carried**: P7 is read first and is a pin, not a hole; if it is a hole, come back with it, and answering "pending" is the fallback. (2) `run.step()` may apply its instant's own inputs. (3) Keep the load-time lint and make the reload's check asynchronous. (4) A future-stamped edit stops being built as it is logged, as a later leaf; this reverses the integrator's decision of 2026-11-29 on `8hm9AK` finding 4. (5) The page's own build check goes, once a glue's rebuild is verified.

**Ben, 2026-11-29, session 20, after row P7 was read:** "Yeah, I think 1 works. We can always throw away history as a last resort, right?" Option 1: fork, and `inputNow` asks the judge on the fork first, moving the run only when the answer is "taken". Throwing away history is not part of the design: it is what a host may do if a run and its log are ever found to differ, and it must be said when done, never silent.

> **Built (2026-11-29, leaf `YtEAOT`): recommendations 1 to 4 and 6, and ruling 5.** Not built here: recommendations 5 and 7 and ruling 4 (leaf `3agJf5`). Differences from the text above: the split has one more module than its table (`checkpoints.js` and `run-api.js` instead of a 450-line `scheduler.js`, plus the new `settle.js`); a forked answer is kept while the run and the log stand (P6's thrash); a fork sets aside the judge's kept records and trials instead of bumping `changes`, and restores the Kernel globals exactly. The live settle after the fork answers "taken" is not redundant: a param wire at an instant before the stamp can widen a declared range, which only the settled run accepts (`kit/run/test/settle.test.js`). What holds it: that test file, `settle-walk.test.js` and its prerelease form (`node --import ./kit/test/verify-lowering.js --test kit/run/prerelease/settle-walk.prerelease.js`, over 9,600 questions on each clock).

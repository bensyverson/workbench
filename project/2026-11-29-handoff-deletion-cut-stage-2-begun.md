# Handoff: the three deletion cuts are in and reviewed, stage 2 is planned and begun, three designs are drafted

*2026-11-29, end of session 18 (the main thread on Fable; agents on Fable and Sonnet; no Opus). Picks up after [the rulings-in handoff](2026-11-29-handoff-rulings-in-first-cut-made.md). This session's commits are `5e13053..a9932b9`, plus this file's. The session ended on the Fable budget, not on the work: four agents were told to stop early, and what each left unfinished is said below. **The next session is expected to run on Opus**, so each open leaf below says whether it is fail-closed and which contract to quote in its brief.*

## Needs Ben's eyes

1. **Nine questions in [the stage 3 draft](2026-11-29-workbench-dialect-draft.md)** (the workbench language as a Dialect). The first decides the design: may the kit's own language read what no other language may (a kit-only read of a held Program's built record), or must the analysis sit outside the Grammar. Question 7 is the stacked view's hits, from Ben's words this session.
2. **Six questions in [the shared values draft](2026-11-29-shared-values-in-a-match-draft.md)**: is a value the tree it spells; a budget of 100,000 values per argument; ruling 9's unit and figure, with the evidence (real use peaks at 14 shapes down).
3. **Five questions in [the judging-an-edit draft](2026-11-29-judging-an-edit-draft.md)**. Its fork design is **not shown sound**: the prototype fails one leg of a prerelease file and the failure was not read.
4. **Decisions the integrator made, each open to overruling**: `.wireEach` and `.leave` are built on `compose()` though it retires at stage 3 ([the build plan](2026-11-29-stage-2-build-plan.md), decision 1); a global a runtime sets during a step is dropped when the step ends, as before the second cut (`554f3ae`); a param wire into a build-time param with no `build` is noted N010 and the run goes on (`cc416e0`); `ctx.warn` is to be added to every check (leaf `G30fik`, row 1).
5. **The stage 2 builder's own decisions** (`5f2922a`): `seamProblem(<port or field>, <value>)` is exported; `program()` stands only as the first argument of a decl slot; a second `defineUI` on one builder wins.
6. **Carried from session 17, still open**: the two tree helper questions; a stacked view's spelling for opaque and hit-ignoring (now question 7 above; the default, pass-through, is Ben's: "Yes, I would think so, but we may want a modifier/builder method that makes a view opaque and/or makes it ignore hits", on issue `TarsN5`); the presets chooser.

## First next session, in this order

1. **Fix issue `kKo27z` before anything builds on stage 2's first two leaves.** The review of `5f2922a` was cut short and still confirmed three high findings and two medium, each with a skipped red probe in `kit/define/test/values-review.test.js`: a Program refused at its hand-over is reported as B020; a ring of stray Programs is dropped with no diagnostic; `ctx.programs` gives its shared, unfrozen backing data through a property descriptor. *Fail-closed. Quote the contract lines in the issue and in the brief the builder had: a holder never gets a held Program's record; a name that is not there is refused, never `undefined`; a wrong value is refused and a fitting one is not.*
2. **Finish that review.** The issue's last paragraph lists what was not reviewed (the differential for one-Program files, mutation of the two test files, `sites.js`, `validate-grammar.js`, views, the docs). Split it in three reviewers, as the reviewer advised: `ctx.programs` and the strict view; call-time matching and the memo; `run`, overrides and views. Leaves `XubCEI` and `jIfDPC` are closed and **not** labeled reviewed.
3. **`G30fik`** (the additions stage 3 needs of stage 2), then **`kNNhEd`** (port families). One agent, `kit/define`. The agent that was stopped wrote no code; its reading notes are on `G30fik` (row 10 is mostly done; row 8 would double S301 in kit/compose; row 12 needs a deferred read). *Fail-closed in `handles.js` (S301) and the call-time checks. Tell the agent to start from the note and read `programs.js`, `handles.js`, `params.js`, `sites.js` and `port-lower.js` directly: `kit/define/README.md` and `grammar.js` are about 60k tokens together.*
4. Then `CXuRtt` and `7tfJ5N` (one agent: `kit/compose`, then `kit/run`), `2bYFNq` (the host), `6fLk0v` (the built-kit dogfood, run by the integrator). *`7tfJ5N` is the run's core: quote "a run is a pure function of the composed record, the params and the log" and the checkpoint rule (PART_FIELDS).* Each has a session 18 note from the stage 3 draft.

Beside that chain, on other files: the deletion's last leaves `RpiwS4`, `kdLrFu` and `XEmBZJ` (notes from both cut reviews are on `XEmBZJ`), which suit a lower tier with the leaf as the spec.

## What happened

1. **The second and third deletion cuts** (`932a60a`, `907449e`): draw lists, layers and the pointer input out of `kit/run` and `kit/compose`; Draw ports, the Draw seam, `colors`, `images` and all of `kit/draw` out of the kit. Every "Retire whole" row of `node scripts/picture-path/sweep.js` is 0.
2. **Reviews of all three cuts and of session 17's unreviewed commits**, each by a fresh agent:
   - `cd5ba90` (the shapes matcher): a real regression found and fixed in `68db400` (one object used twice: 135 s at 8 deep, against 0.2 s before), then verified against a no-reuse copy (`a9932b9`, a prerelease file). Four findings filed as `GvlgFe`.
   - `a08c57c` (the param apply path): the split held; six findings filed as `17VQjR` and fixed in `cc416e0`, then verified (`56d746a`).
   - `932a60a`: a rewind no longer restored a part's Kernel globals; fixed in `554f3ae` (issue `HwXwNX`).
   - `907449e`: nothing serious (`ddd86a2`).
3. **Stage 2**: both drafts' API sections revised into one API and the build split into seven leaves (`5e13053`, [the plan](2026-11-29-stage-2-build-plan.md)); an eighth, `G30fik`, added from the stage 3 draft. The first two leaves are built (`5f2922a`): `program()`, `handle()`, `ctx.programs`, a file of several Programs, views known through `defineUI`.
4. **Three design drafts**, docs only: stage 3 (`9555f61`), shared values in a match, and judging an edit (both in this file's commit; both partial, each listing what it did not get to).

## Review

- **Reviewed independently this session:** `cd5ba90`, `a08c57c` with `55dc6b8` and `bef68aa`, `932a60a`, `907449e`. The fixes `68db400` and `cc416e0` each had a fresh verifier.
- **Unreviewed, and first next session:** `5f2922a` beyond the five findings of `kKo27z` (item 2 above). `554f3ae` (the rewind fix, by a Sonnet agent from a quoted fix) was read by the integrator only.
- **Read by the integrator in part:** `907449e` (the files that stay, not the 31 deleted) and `5f2922a` (`shapes.js`, `record.js`, `tags.js`, `programs.js`; not `grammar.js`, `params.js`, `sites.js`).

## Open, by issue

- **`kKo27z`**: above.
- **`GvlgFe`** (the matcher): four findings and a hang older than both memo commits (three shapes and one shared object), isolated in the shared values draft: names that are each other reach the matcher only by a direct `matchShape`, and the memo was all that ended it. The draft's design would close all of them and delete most of the memo's conditions. Its probe scripts are in `local/shared-values-draft` and `local/shapes-review-2` (gitignored).
- **`Viagv7`** (run and host leftovers): two notes added (a wired Control's commit behind a waiting input, with a skipped probe; two older findings in `kit/run/compile.js`). **`node scripts/judge-cost/measure.js` throws at HEAD**: its particles package declares `colors` and a Draw seam, refused since the third cut. The judge draft measured on `a08c57c` and on a port to another fixture; its probes are in `local/judge-draft`.
- **`TarsN5`**: Ben's words on item 1 are recorded there.
- **`XEmBZJ`**: carries the cuts' leftovers (`isBytes` with no caller, an unread `outputs` in `defineUI`'s validation, harness files the sweep still lists, `scripts/lens-trial/run.sh` defaulting to a mode the kit now refuses).
- `kit/define/grammar.js` is 884 lines and `kit/run/scheduler.js` over 900: both are owed a split (the judge draft plans the scheduler's).

## Prerelease

`npm run test:prerelease` at `a9932b9` with this commit's files: 38 tests, 37 pass, 1 skipped (the hang probe above), 71 s. The fast suite is 3,977 tests (0 fail, 13 skipped with this commit's five review probes) in 20 to 40 s.

## Worktrees

All of this session's are removed but any the harness still locks: check `git worktree list`, and remove each with its branch once `git -C <worktree> status --porcelain` shows nothing that is not on main. Everything they held is integrated.

## A `rule:` note

A subagent's bare `contextfill` prints the main session's fill; it must read its own line in `contextfill --agents`. And a compound shell command whose path contains the repo's scratchpad name can trip the worktree isolation check; a script file run as one plain command gets through. Both are in `project/gotchas.md`.

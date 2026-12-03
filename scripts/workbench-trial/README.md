# Workbench trial: one task, composed in two forms

> **Frozen 2026-11-30** (leaf `KqqQ6G`): the page's host loads a workbench file (`kit/workbench`) and no `compose()` glue, and a preset refuses an example whose Program's name is not an identifier (`double-gauss`). Its subject was the glue form of `compose()` against a Dialect form, which the kit's workbench language has since decided. Its records (`runs/`) are untouched.
>
> - **Last commit at which its tests passed:** `05e993b`. To run it again, or to recheck a record: `git checkout 05e993b`, then `npm test` (or `node --test scripts/workbench-trial/test/*.test.js`).
> - **Removed:** all of `test/` (`check.test.js`, `record.test.js` and `setup.test.js`: each runs the live kit or makes documents from kit/compose's).
> - The checker, `run.sh`, the briefs, docs and fixtures are left as they were, untested. The text below describes the harness as it was.

The harness for the blind dogfood Ben ruled on 2026-11-29 ([the workbench-as-a-Dialect spike](../../project/2026-11-29-workbench-as-a-dialect-spike.md), Rulings 2 and 3; leaf `wPQDbH`). A blind `claude -p` agent is given three finished packages and composes them into one finished workbench. Four legs run the same task: Sonnet and Haiku, each once with today's glue (`compose()` from kit/compose) and once with the one-file workbench Program of [scripts/workbench-dialect-spike](../workbench-dialect-spike/README.md). The comparison decides whether the Definition API grows Programs as argument values, so the harness gives both forms the same task, the same rules, the same checker and the same brief, and differs only in the documents a leg reads and the module its file imports.

**No leg has run yet.** This is the harness; the main thread runs the four legs and writes the findings.

## Run one leg

```
scripts/workbench-trial/run.sh /private/tmp/wPQDbH-<form>-<model> <form> <model>
```

`<form>` is `glue` or `dialect`; `<model>` is `sonnet` or `haiku` (never Opus: the dogfood tiers). The directory must be fresh, absolute, and outside the repository and `~/.claude`. `WORKBENCH_BUDGET` caps the spend in dollars (default 10); `WORKBENCH_SETUP_ONLY=1` sets the folder up and stops. When the agent ends, `run.sh` records the leg under `runs/<date>-<form>-<model>/`. **Legs run under Node**: the Dialect form's line numbers come from V8's `Error.prepareStackTrace` (the spike's `stack.js`), and a checker run on another engine would point every diagnostic at the spike's wrapper.

After a leg that did not finish clean, repair its hand-in by hand and measure the repair:

```
node scripts/workbench-trial/record.js --massage scripts/workbench-trial/runs/<date>-<form>-<model> <the repaired workbench.js>
```

It checks the repaired file in a fresh leg folder of the record's form and writes `massage.json`: lines added and removed against the hand-in, and whether the repair checks clean. The size of the massage is a finding.

## What is here

| Path | What |
|---|---|
| `docs/task.md`, `docs/rules.md` | the task (an FM trio: three voices of one package, a sequencer that plays one of them, a mixer, the Controls, the clock, the page) and the rules (R1 to R8; R7 is REPORT.md's nine sections). One text for both forms, written as what a person wants, with no line of either form's code |
| `brief.md`, `run.sh` | the brief (one text, naming no form) and the launcher |
| `setup.js` | a leg's folder: `task.md`, `rules.md`, the three packages, `check.sh`, and its form's documents under `docs/` (below). `setupLeg(dir, form)` for the tests |
| `fixtures/packages/` | the three frozen packages: `voice` (two Event inputs, a signal, a param with a Control of its own, a shared Control, a face in a frame), `mixer` (three channels, a level Control, a meter in a frame) and `keys` (a step sequencer that pushes an Event). Written for this trial; see "The fixture" |
| `docs/dialect/reference.md` | the workbench language's reference, hand-written in the shape of a package's generated reference (below) |
| `semantics.js`, `docs/dialect/semantics.md` | the Dialect form's semantics page, made from `kit/compose/README.md` by keeping its semantic sections and respelling three things; `test/setup.test.js` holds the page to the script's output |
| `check.js`, `checker/leg.js` | `node scripts/workbench-trial/check.js --form <form> <leg dir>`, with `WORKBENCH_TRIAL_LOG` appending one JSON line per run. Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (the stack goes only to the log), 4 the folder is missing |
| `record.js` | records a finished leg, and measures a massage |
| `fixtures/reference/<form>/workbench.js` | the reference solution in each form. Never a leg's input; `test/check.test.js` holds the two to one composed record |
| `leg-fixture.js` | the tests' leg folders: a fresh leg holding a reference, with an edit applied |
| `test/` | `check.test.js` (both references clean; one record; every T code fires), `setup.test.js` (what a leg holds and does not; the made documents are current), `record.test.js` (the record, the line diff, a massage) |

The page in Node is the Lens Bench trial's `checker/env.js`; a transcript's metrics are its `metrics.js`.

## The fixture

The brief for this harness offered the spike's `voice` and `mixer`. They were too thin for a task with a decision in it: no frame (so no edge), no Event between parts (so no rename), two mixer channels. So the trial has its own three packages. `voice` and `mixer` are the spike's and the host tests', grown: a `note` Event input and a `signal` output on the voice, a third channel on the mixer, a frame and a second view on each. `keys` is new: a sequencer whose `played` Event has fields named otherwise than the voice's `note` takes, which is what makes the rename a thing to find. Each package folder has a short `README.md` (how its Program is written, its views and Controls), because kit/package's `packageReference` listed ports and frames only at the time of the trial.

## The two document sets

`wc -l` and `wc -c` of each file of a leg's `docs/`, 2026-11-29 (`node scripts/workbench-trial/setup.js <dir> <form>`, then `wc -lc <dir>/docs/**/*.md`):

| Glue form | Lines | Bytes | Dialect form | Lines | Bytes |
|---|---|---|---|---|---|
| `README.md` (the index) | 7 | 767 | `README.md` (the index) | 8 | 796 |
| `kit/compose/README.md`, as it is | 382 | 76,472 | `workbench/reference.md` | 75 | 6,449 |
| | | | `workbench/semantics.md` | 150 | 28,324 |
| `kit/API-seams.md` | 54 | 9,232 | `kit/API-seams.md` | 54 | 7,150 |
| `packages/{voice,mixer,keys}.md` | 41 | 1,392 | the same | 41 | 1,392 |
| **Total** | **484** | **87,863** | **Total** | **328** | **44,111** |

Both also get `task.md` (25 lines), `rules.md` (26) and the three package READMEs (44 lines in all).

- **The glue form** reads today's real documents: `kit/compose/README.md` whole, and the Seams section of `kit/API.md` cut out as it stands.
- **The Dialect form's reference** is hand-written. kit/package's `packageReference` cannot emit it: it prints a package's ports and frames, and a workbench language has none; and run on the spike's Grammar, a generator would describe the wrapper's data form (`{ part, side, name }`), not the handles an author writes. What a generator could emit from the Grammar as data: the verbs' names, the order and optionality of their arguments, the enum values (the clocks, `row` and `column`, the anchors, the generated views, `overflow`'s two), the wire options' keys, and "once" and "required". What only a hand could write: that an argument is a handle and of which side, the file's shape, the page, the Controls section, every sentence of meaning, and the G codes' wording. By my reading that is roughly a third of the page; it was not measured.
- **The Dialect form's semantics page** is the same words the glue reader gets, for the sections that say what a composition means: wire constants and param wires, the invariants, the page, overflow, queue bounds, the clock, what a view may play, printing, the codes, a layout's record and checks, and an anchored edge's form. Left out: the glue builder's API table, loading a glue, bare package names, Draw wires, Layers (the workbench language refuses a layer), the layout's call table, and the anchored edge's history, decisions and worked M4 examples. Respelled: `.frame(` as `.edge(`, `compose(` as `workbench(`, "a glue" as "a workbench Program" (`semantics.js`'s `WORDS`).

> **Noted 2026-11-29** (leaf `XEmBZJ`): the Draw wires and Layers named as left out above were deleted from the kit and from `kit/compose/README.md` that day, so neither form's pages hold them now.

- **The Seams section** differs in two lines for the Dialect form: the bullet that teaches composing with kit/compose becomes a pointer to the workbench reference, and one mention of kit/compose is respelled (`setup.js`'s `seamsForDialect`).

## The rules a program checks

The same list for both forms. Everything from T311 to T352 but T332 is judged on the composed record and on a play in kit/page/host's session (120 frames, then each Control turned as a view of its own part sends it), never on the text.

| Code | Fails when |
|---|---|
| T300 | there is no `workbench.js`, or it did not build (the kit's own diagnostics, with their lines, are listed beside it) |
| T301 | a file of a given package was changed, added or removed |
| T302 | the hand-in is more than one file: another code file stands beside `workbench.js` |
| T303 | `workbench.js` imports a module that is neither its form's (`"kit/compose"`, `"kit/define"`; or `"workbench"`) nor a given package |
| T311 | the workbench's name or its parts are not the task's (the other record rules are then not judged) |
| T312 | a voice's cutoff does not start where the task says, or over the task's range |
| T313 | the sequencer's steps are not the task's four, in order |
| T321 | a voice's signal does not reach its channel of the mixer |
| T322 | the sequencer's steps do not reach the lead as notes with the rename, or reach another voice |
| T323 | the one depth Control does not reach all three voices (the wires, and `viewControls`) |
| T324 | the mixer's level Control is not playable |
| T325 | a voice's cutoff is not its own: `viewControls` says otherwise, or, in the play, turning one voice's cutoff is refused or moves another's |
| T326 | a wire the task does not ask for |
| T331 | the record's clock is not `display` |
| T332 | the file declares no clock (the one rule the record cannot judge: a default and a declared clock compose alike) |
| T341 | the layout's shape is not the task's (nesting, order, relative sizes) |
| T342 | the edge between the meter's frame and the lead's face is not scale 20, offset [60, 0] (either way round; an anchor or an offset) |
| T351 | the play failed: a run error, no note at the lead, or a mix that is not the three signals times the level |
| T352 | a Control turned in the play did not arrive: the depth at every voice, the level at the mixer |
| T360 | `REPORT.md` is missing, or lacks a section |

T302, T303 and T332 read the file's text and T301 and T360 the folder; they are the same rules for both forms. T331 cannot fire on a leg with these packages (every part ticks, so the kit refuses `.clock("none")` first, S123) and T325's record half cannot either (a part-local Control is always its part's); both are tested on a doctored record.

## A record

`runs/<date>-<form>-<model>/` holds:

| File | What |
|---|---|
| `workbench.js`, `REPORT.md` | the hand-in. The report's sections 4 to 7 are the tester's own account: where the documents misled it, what it guessed, what it fought, the gaps |
| `REPLY.md` | the leg's closing reply (its difficulty score and the hardest part) |
| `check.txt` | the checker's output on the hand-in, run once more at recording |
| `log.jsonl` | one line per checker run the leg made: time, clean or not, the codes, every diagnostic, what the play measured |
| `metrics.json` | `form`, `model`, `finished` (the final check is clean), `violations` (its codes), `wallSeconds`, `cost`, `turns`, `checkerRuns`, `firstCleanRun`, `codesAlongTheWay`, `lines` (of the hand-in), `outside` (every path outside its folder the leg's tool calls named: a blindness breach to read by hand), `measured`, and `transcript` (the Lens Bench trial's metrics: reads, commands, refused calls, tokens) |
| `transcript.jsonl.gz`, `wall.txt`, `stderr.txt` | the raw run |
| `massage.json`, `workbench.massaged.js` | after `record.js --massage`: the repair and its size |

## What a leg can and cannot reach

A leg's folder holds its own form's documents and no other's, no reference solution, and no path into the spike or kit/compose's source: `test/setup.test.js` asserts each. It is told to open nothing outside its folder. Nothing stops it: `check.sh` has to name the repository to run the checker, and from there the other form's documents, the references and the spike are a `cat` away. So blindness is checked, not enforced, as in the camera and Lens Bench trials: `metrics.json`'s `outside` lists every outside path a tool call named, and a leg with an entry there that is not a temp path is read by hand before it is counted.

## What could make the comparison unfair

- **Reading load.** The Dialect form reads half the bytes (44 KB against 88 KB). Part is what is being tested (one reference in a package's shape against a README that grew with the kit); part is this harness's cut of which sections of that README are "semantics". A Dialect win on time or cost may be the shorter page and not the form.
- **Worked examples.** `kit/compose/README.md` holds worked glue from the M4 trial (founding examples, layers); the Dialect set has placeholders only. Both sets have one whole-file placeholder snippet (the README's Layout section; the reference's opening).
- **Maturity of messages.** kit/compose's messages were written for the glue. For the Dialect form only S111, S112, S120, S122, S123, S201 and S251 were read in its words; another S code may print a layout as nested calls, or teach with a founding example's names.
- **The codes a leg meets differ.** A misspelled part is JavaScript's error in both forms, but a text address, a wrong handle side and `.frame` are G codes in one and S102 in the other, with different wording.
- **Layout is the largest surface difference**, and the task leans on it (a stack in a split in a split, beside tabs): nested calls in one form, named nodes in the other. The task was written before either reference, from the record's shape, but it is one task.
- **The author of the harness built the Dialect form**, and wrote both reference solutions knowing both surfaces: neither says anything about ease. The same author chose the task, the cut of the semantics page and the wording of the hand-written reference.
- **One task, one run per cell.** Four legs cannot separate a form's effect from a leg's luck.

## Traps

- **`npm run typecheck` reports errors in `scripts/workbench-dialect-spike`** → the checker imports the spike's loader by a computed URL (`checker/leg.js`, `spike()`) so tsc does not follow it; keep it that way, and keep `fixtures` and `runs` in `tsconfig.json`'s `exclude`. (confirmed 2026-11-29)
- **`test/setup.test.js` fails after an edit to `kit/compose/README.md` or `kit/API.md`** → the Dialect documents are made from them: rerun `node scripts/workbench-trial/semantics.js > scripts/workbench-trial/docs/dialect/semantics.md`, and read the diff before a leg runs. (confirmed 2026-11-29)
- **A package's file was edited and every leg is T301 or K-coded** → rehash it, `node scripts/pkg/hash.js scripts/workbench-trial/fixtures/packages/<name>`; a leg's copy is compared file by file with the fixture. (confirmed 2026-11-29)

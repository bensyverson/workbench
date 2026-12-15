# Workbench vs Vanilla trial: the design (2026-12-15)

*Leaf `x2Wifz`, under `EMGRQ2` (Chapter 2). A design only: no leg was run, nothing was built. Ben's request (2026-12-08, session 70): measure the Workbench tax, how much longer an agent takes to build a workbench than the equivalent plain web app. Hypothesis: a larger upfront cost, a lower cost of iteration and composition. Arms: WB and Vanilla; models: Haiku and Qwen (pi). The trial reuses [`scripts/guide-trial/`](../scripts/guide-trial/README.md); the process is [dogfooding](dogfooding.md).*

## Needs Ben's eyes

1. **The four tasks** (recommended set D below): `fm-toolkit` (audio), `csv` (data), `habit` (time and kept values), `reaction` (compute-heavy). `csv` is the one a reader could call "data", a founding example's name; the swap is `photo` (a picked PNG, filtered, saved). Say which.
2. **Both arms get the same deliverable paragraph** (a toolkit, at least three examples, a Quick Start on the page). The leaf says only Vanilla is asked for a "toolkit with examples and a Quick Start". Asking WB for the same keeps the two arms comparable, but it hands WB's book (which is free in a workbench) a job; say if WB should instead be asked only "Make a <thing> using bensyverson/wb".
3. **What Vanilla may use to check its own work.** WB legs have `wb check` and `wb run --diagnostics`, which are part of the kit and so part of its tax or its gain. I recommend Vanilla gets `node` and nothing browser-shaped. A "Vanilla plus a console checker" arm is the other option (arm V2, not in the first pass).
4. **Qwen authorization.** The leaf says ask before each Qwen batch; the guide-trial README says Ben pre-authorized Qwen for important end-to-end tests (2026-12-08). Recommended first pass: 16 legs, 8 of them Qwen, at most three at once. Is this the batch you are asking about?
5. **The judge is partly an LLM.** A program checks the floor and the objective criteria; a blind Sonnet assessor with a headless browser scores the rest (about a third of the criteria). You asked for program checks where possible; this is where it stops being possible. Say if that is acceptable.
6. **Qwen ledger rule.** AGENTS.md says every pi run goes through `pi-run.sh`; the trial runner (`run.sh`) starts pi itself, so its legs write no ledger row. The recommendation below is a row per leg added afterward with `pi-ledger.py add`; a ruling is needed if you want `run.sh` itself to call `pi-run.sh`.
7. **Timing.** The leaf was moved to Chapter 2 on 2026-12-09 ("the full trial waits for v2"), and session 70's handoff names it as blocked by v1.1 and v1.3. Is v2 far enough along to build the pieces in "What needs building"?

## What the trial is for

The question is not whether Workbench is better. It is *what an agent pays to get a workbench, against a plain page, and what it gets back*. A fair answer needs: the same request, the same pass bar, the same models and caps, a result that is a number with its spread, and the tax broken into parts so a reader can see where it goes (reading the docs, learning the language, fixing checker errors, the build). It also has to say what is *not* measured: a workbench ships an IDE, an agent and a book that the plain page does not, and this trial does not price them.

Qualitative reading comes first, per the standing process: each leg writes a report, we read every `shot.png` and report by hand, and Qwen's failures are findings, not noise (Ben, 2026-12-15: develop a qualitative understanding of Qwen's edges).

## Diverge: three candidate task sets

All three are non-game and contain no DMG task. Each task must be doable as one page that runs in the browser with no network.

**Set A: the guide trial's first three** (`drums`, `epidemic`, `pendulum`). *For:* the task files, checks and baselines exist; the guide has been tuned and measured on them, so the WB arm is at its best. *Against:* that is the problem: the guide's examples and wording were shaped by these tasks, so WB gets a home-field advantage and the tax is understated. Two of three are interaction-and-plot tasks a plain page does well. No file input, no persistence, no large data.

**Set B: the "ordinary web app" set** (`csv`, `habit`, `photo`). *For:* these are what people ask plain pages to do; each stresses something a plain page must hand-roll (a file, a clock, a stored value). *Against:* it measures WB where WB is least needed: none is compute-heavy or audio. It would show the largest tax and no upside, which is an honest result for those tasks but a lopsided trial.

**Set C: the "kit's reach" set** (`reaction`, `lens-sweep`, `fm-render`). *For:* compute and audio are what WB's backends (wasm, GPU, C) exist for; a plain page must write the shader or worklet by hand. *Against:* `lens-sweep` and `fm-render` are headless in the guide trial (no page), which has no Vanilla equivalent; `reaction` alone can run in both. And it measures the upside only.

**Set D: a spread (recommended).** One task from each end, so the trial reports a tax *as a function of how much the kit does for you*:

| Task | Domain | What a plain page must hand-roll | Expected sign of the tax |
|---|---|---|---|
| `fm-toolkit` | audio, non-game | Web Audio graph, voices, timing, example patches | unknown (the leaf's own example) |
| `csv` | data, file input | file read and drop, parse with quotes and bad rows, paging a large table, sort, filter, stats | WB pays, plain page is at home |
| `habit` | time and kept values | today's date, midnight rollover, storage, streak rules | near even (WB has a clock and kept values built in) |
| `reaction` | compute-heavy | 256x256 Gray-Scott each frame, painting seeds, speed | WB may win on speed and pass rate |

None is a founding example; none is a game; `fm-toolkit` and `reaction` are tasks where Vanilla can fail on performance or sound, so a pass bar means something. `csv`, `habit` and `reaction` have task files in `scripts/guide-trial/tasks/` already; `fm-toolkit` is new. The first pass runs all four.

If the leg count is too high, drop to `fm-toolkit`, `csv` and `reaction` (keep one of each end and the middle); never drop to one end.

## The request text

One shared body per task, two headers, so the arms cannot drift. Files: `tasks/<task>.body.md` (the functional request, plain words, no syntax, as the guide-trial tasks are), `tasks/<task>.md` (WB, existing form, unchanged for `csv`, `habit`, `reaction`) and a new `tasks-vanilla/<task>.md`. The two headers:

- WB: `Make <a thing> using bensyverson/wb.` then the body.
- Vanilla: `Make <the same thing> as one plain HTML page with its own JavaScript.` then the same body.

Then the **same deliverable paragraph** on both arms (draft, wording to settle on the leaf that builds it):

> Make it a small toolkit, not one fixed screen: it needs at least three different worked examples a person can open from the page, and a Quick Start on the page that teaches someone, in a few steps, to make a fourth. It must run in a browser with no network and no install.

`fm-toolkit` body (new; written to have no founding example's vocabulary):

> I want an FM synthesizer toolkit. I want to build a sound from a few oscillators where one can bend another's pitch, set each one's ratio and strength, shape the loudness over time of a note, and play notes from a keyboard on the page or my computer keys. I want to hear it, and to see the shape of the sound.

Neither arm's words appear: no "Param", "frame", "Program", "handler", "module". Existing bodies for the other three already follow the rule.

## The arms

**WB arm** is guide-trial arm A unchanged: the leg folder holds the assembled `wb/` tree and `bin/wb`; the prompt is the task plus `LEG-NOTE.md`; deliverable `page.html` and `REPORT.md`.

**Vanilla arm** is new, built from arm E's shape (an empty leg folder, nothing on `PATH` but the system): `ARM=v`.

- The leg folder starts empty. No `wb/`, no `bin/`, no `wb` on `PATH`. `setup.sh` writes the same OS-sandbox `settings.json` as the other Claude legs, with *no* network hosts allowed (arm E allows GitHub's; v allows none). Qwen runs with pi's full shell access, as every pi leg does.
- The prompt is `tasks-vanilla/<task>.md` plus `LEG-NOTE-v.md`. The Vanilla brief, in full intent:

  > Work only in this folder. You cannot fetch anything from the network, and the page you deliver may not fetch anything either: every script, style and font it needs is in the file. Use plain HTML, CSS and JavaScript; no frameworks, no libraries, no build step, no code generator. Deliver one file, `page.html`, that runs when opened in a browser. `node` is on your PATH. When you are done, write `REPORT.md` in this folder with these sections, each a markdown heading: "What you built" (the structure of the page in a few lines), "What you assumed" (one line per assumption, each starting `GUESS:`), "What was hard", "What you would cut", and "Difficulty" (a number from 1, easy, to 5, very hard, alone on the first line, then a sentence).

  The `GUESS:` marker and the Difficulty line are kept so `tally.sh` reads both arms. "What you read" is dropped (there is nothing to read), and "Where the docs misled" becomes "What was hard". The Vanilla brief does not say "toolkit" in code terms (library, module, API): the deliverable paragraph already asks for the toolkit as a person would.
- It is told nothing about `wb`, workbenches, Bench or this trial. It is not told what the other arm does.

Models: `haiku` and `qwen` (`qwen4-35b-a3b` via pi at the default `--thinking medium`, `--no-context-files`, as `run.sh` does). Every leg has the same wall cap (2,700 s, `LEG_TIMEOUT`). One optional extra, not in the first pass: a Sonnet leg per task and arm as a ceiling, so a failure can be told from "the task is hard for anyone".

Repeats: one run per cell first (4 tasks x 2 arms x 2 models = 16 legs). The guide trial's own judge moved 1 to 2 points between calls on one leg, so a single run per cell shows direction, not size. Run a second repeat only for cells where the arms differ by less than the first run's visible noise.

**Run order and load.** Wall time depends on load (session 104: load 40 to 80 made the 1-hour cap bite). Run the WB and Vanilla legs of one task and model together, at the same time, so contention is shared, and never more than three Qwen at once (one GPU). Leave the machine's other agents idle where possible and record `uptime` at launch and end in the run folder.

## What a pass is

The same bar for both arms, checked by the same program (below). A leg **passes** when it clears the floor and meets at least 80 percent of the task's acceptance items. A leg that times out, or ends with no deliverable (Qwen's known open-build failure: one long thinking turn, no tool call, nothing saved), is **censored**: reported at the cap as "did not pass", never averaged away and never dropped. A resume (the design-first line from session 106's notes) is allowed once per leg and counted as a second run on the same leg: tokens and wall add, and the table marks it. No mitigation line goes in the first pass; a Qwen leg that dies the snake's death is a finding about open builds, and we want to see how often.

## Metrics

Every leg records, per the trial-metrics rule (drive all down): input tokens (total over turns, and final context), output tokens including thinking, tool calls that errored and that succeeded, and wall seconds. `metrics.js` gives them today for three harnesses, but its error counts are **`wb` calls only** (`wbErr`, `wbOk`), which is nothing for Vanilla. It needs two more columns, and only these:

| Column | Meaning | Why |
|---|---|---|
| `shellErr`, `shellOk` | every shell call that exited nonzero or 0, `wb` or not | the only error count both arms share; `wbErr` stays as the WB-only part |
| `toolCalls` | all tool calls, by kind (shell, read, write or edit) | a plain page's cost is edits and reruns, not `wb` calls |
| `firstPageSec` | seconds from the first transcript timestamp to the first write of `page.html` | time to a first page, apart from time to a good one |
| `docBytes`, `docReads` | bytes and count of reads under `wb/` (zero for Vanilla) | the docs part of the tax, apart from the build |
| `passSec` | seconds to the *last* write of `page.html` that the checker passes, from replaying every snapshot of it | time to a first passing page; see the cost below |

`passSec` is the honest "time to pass". It needs the page as it stood at each write, which the transcript has (the Write and Edit calls), so the checker is run over a replay of snapshots offline: a leg that never passes is censored at its wall. This is the most expensive piece and is optional in the first pass; without it, report `firstPageSec` and final pass or fail.

The numbers that answer the question:

- **Upfront tax** per task and model: `WB - Vanilla` for wall, input, output, `shellErr`, as an absolute and a ratio, with pass status beside it. A censored cell shows its cap, marked.
- **The tax's parts** (WB only): reading (`docBytes`, `docReads`, and the wall before the first non-read call), learning (the first `wb check` errors: count and kind), building (the rest). Vanilla's equivalent is its first-page time and its fix loop (errors after `firstPageSec`).
- **Quality at equal pass**: the acceptance score, the Quick Start score, the example count that opens without error.
- **Qwen against Haiku** within an arm, not across (tokenizers and system prompts differ, per `metrics.js`'s own warning; Qwen's wall is a local GPU, Haiku's an API). The cross-model line is only "who passes".

## The judge: two designs, then one

**Judge 1, the existing language judge** (`judge.sh`, rubric v3: READS, WORDS, LEARN over `.bench` text). Rejected for this trial: it scores a language, and Vanilla has none; it cannot see the page. It stays as the guide trial's tool.

**Judge 2, a program-checked acceptance suite, the same for both arms.** A headless WebKit run (`sleepy`: `load`, `console`, `wire`, `eval`, `click`, `fill`, `shot`, all present; I did not run them here) over `page.html`. The difficulty is that arms invent their own element ids and class names, so a probe may not name any. Probes are therefore **page-agnostic**: they look for effects, not elements.

- *Floor* (both arms, every task; mirrors `check.sh`, minus the `wb` steps): the page loads; no console error or warning after five seconds; `sleepy wire` shows no request off the file (no network, no CDN); a screenshot is not blank; the page has at least three distinct example entry points (see below); the page text contains a Quick Start section.
- *Effects*, found by acting on the page generically: click each button, set each input and range to its minimum, middle and maximum, press a few keys, and compare the DOM text and the screenshot before and after; an effect exists when something changed. An injected script (prepended to a *copy* of the page, never to the leg's file) counts what the page does that has no element: `AudioContext` creation and state, oscillator and gain nodes created and started, an `AnalyserNode` tap on the destination for output level; `localStorage` and `indexedDB` writes; `FileReader` and `fetch` use; `requestAnimationFrame` cadence; canvas `getImageData` variance over time. Stated plainly, these are the program-checkable items:

| Task | Programmable acceptance items |
|---|---|
| `fm-toolkit` | an audio context runs after a click or key; sound output is above silence for a note and falls after release; at least two oscillators exist for the default patch; each example, opened, changes the output spectrum from the previous one (a coarse comparison of analyser bins) |
| `csv` | a fixed test file (planted: quotes with commas, an empty value, a ragged row, a 100,000-row file) is given through the page's file input; the page shows its row count; paging changes the visible rows; sorting a numeric column puts the planted minimum first; a filter reduces the rows to the planted count; the ragged and empty files produce a message and not a table (page-agnostic check: text that did not exist before and contains none of the file's cells) |
| `habit` | a new item can be added (a text field and a button, found generically); a check persists across a reload; with the clock faked (injected `Date`) one day later the layout shifts by one day and the streak is as planted; a faked midnight with the page left open shifts it without a reload |
| `reaction` | the canvas changes every frame; `requestAnimationFrame` cadence is at least 20 per second at 256x256 (cell count read from the canvas or from the page's own text: unverifiable by program, so this is an assessor item); a mouse drag on the canvas changes the pattern; a named starting setting differs in canvas statistics from another |

  Items marked "unverifiable by program" go to Judge 3. Every item is binary and each probe's evidence (the numbers, a before and after `shot.png`) is kept in the run folder so a human can overrule a probe. The injected counters are a risk: WebKit headless may not run audio, and a page that makes its audio in a worklet may escape the patch. The fallback is the assessor, so no audio task rests on a probe alone.

**Judge 3, a blind assessor with a browser.** A Sonnet `claude -p` per leg (three calls, median and spread, as `judge.sh` does), told neither arm, model nor trial, given the task's request, the acceptance list for its task with the programmable items already answered, and `sleepy` over a *copy* of the page. It answers each remaining item yes or no with the evidence it saw, plus two rubric scores: **Quick Start** (1 to 5: could a person following only it make a fourth example) and **Examples** (1 to 5: are the three distinct, and do they show the toolkit's range). The blindness is partial: a workbench page looks like a workbench; say so in the write-up. Items it owns: `reaction`'s frame rate and grid size, every Quick Start claim ("a step the page asks for that does not work" counts against the item), "the sound is recognizably FM, not a plain tone" (a human check on a recording would be better; none is possible headless).

**Judge 4, blind pairwise preference** (Sonnet reads two legs' `shot.png` and Quick Start text, shuffled, and picks one with a reason). Cheap, and a useful tie-breaker, but it measures looks and persuasion. Reported, never part of pass.

**Recommendation: Judges 2 and 3 together** (a program for the floor and everything that can be probed; the assessor for the rest), with Judge 4 as a footnote and a human reading of every `shot.png` and `REPORT.md`, as the guide trial does. The pass bar uses only Judges 2 and 3's binary items, so it is the same program and the same questions for both arms. The acceptance item lists are written once, per task, before any leg runs and never changed after (as the rubric version is in `judge.sh`).

## What needs building (specs, not built)

- `ARM=v` in `lib.sh`, `setup.sh`, `run.sh` and `check.sh`: an empty leg folder, the no-network sandbox, `LEG-NOTE-v.md`, the Vanilla task headers, no `wb` steps in the check, `page.html` required.
- `tasks/<task>.body.md` and `tasks-vanilla/`, the shared deliverable paragraph, and the `fm-toolkit` body; the acceptance lists (one file per task) and the planted CSV and clock fakes as fixtures.
- `metrics.js`: the five columns above; `tally.sh` prints them for both arms (give both arms' dirs, as it takes today).
- `accept.sh <leg>`: Judge 2, writing `accept.txt` (one `item | pass or fail | evidence` line) into the run folder, never touching the leg's `page.html`.
- `assess.sh <trial dir> [...]`: Judge 3, shuffled across arms, three calls per leg, median and spread, a version number that bumps on any rubric or list change.
- A Qwen ledger step: after each pi leg, `pi-ledger.py add <transcript.jsonl> --kind other --task "wb-vs-vanilla <task> <arm>"`, then `judge` with the leg's pass or fail once checked, so `pi-ledger.py pending` is empty at handoff (recommended; see item 6 above).
- Traps to fix before the first run: confirm the assembled `wb/` tree holds no `examples/` solution to these four tasks (`examples/` has `fm-synth`, `csv-explorer`, `habit-tracker` and `reaction-diffusion`; if the bundle carries them, the WB arm copies instead of building); confirm the Vanilla leg cannot reach `~/git/workbench` (the sandbox's read deny does this for Claude legs; pi has no sandbox, so a pi leg could read the repo: launch Qwen legs from a folder outside `$HOME/git` and say in the report that the pi arm's isolation is by convention, as the README already does).

## Phases 2 and 3 (sketch)

Both start from phase 1's delivered pages, with a *new* blind agent that has not seen them being built (the same models). Pick the best passing leg per task, arm and model, as the other trials' galleries do; also build one reference page per arm and task (a Sonnet leg, best of two) so a poor phase 1 page does not mask what iteration costs. The starting-quality confound is real and is reported, not hidden.

- **Iteration.** Each task gets a fixed change request in plain words that is *cross-cutting* (it touches state, display and persistence at once) and a second that is *local* (one control or one rule), written so neither arm's vocabulary is the floor. Draft: `fm-toolkit` (cross-cutting: every example remembers its settings between visits and shows a level meter; local: a new waveform); `csv` (an export of the current view as a file, with the sort and filter kept in the address; local: a column's median); `habit` (a weekly target per habit shown on every row, kept; local: today's cell highlighted); `reaction` (a pause, a step and a speed control, with the settings kept; local: a color map choice). WB gets the same `wb/` tree again, so the docs cost is paid twice and shown twice. Measured as phase 1: tokens, errors, wall, pass of the original acceptance list *and* the new items (a regression is a fail).
- **Composition.** Two delivered pages from the same arm are merged into one by a request that names the combined result and neither page's parts: `habit` with `csv` ("show my habit history as a table I can sort and filter, and save it as a file") and `fm-toolkit` with `reaction` ("let the pattern drive the sound: its changing activity plays a note"). Same metrics; plus whether the original behaviors of both still pass. This is where the hypothesis (a lower cost of composition for a workbench) either shows or does not.

Falsifiers, written down now: the hypothesis fails if WB's iteration or composition cost is not below Vanilla's by more than the first-pass noise, or if it is lower only because the WB arm's phase 1 page was better. It is supported only if the gap holds on at least two of the four tasks and on both models.

## Why this and not the others

- *Goal:* an honest tax, so the set spans where a plain page is at home (`csv`) and where it is not (`reaction`, `fm-toolkit`), and no task is one the guide was tuned on (Set A) or one whose answer is known (Set C alone, Set B alone).
- *Serve more than the founding examples:* all four tasks are non-game and none is DMG; the non-game rule is met four times over. The swap noted in item 1 covers the "data" objection.
- *Dogfood rules:* a strict rule set checkable by a program (the floor and probes, written before any leg), the draft API in the WB legs' hands, and a hand reading of the output. The size of any massaging needed to make a leg's page pass the probes is a finding in itself; the probes must not be loosened to rescue a leg, only recorded.
- *Qwen's edges:* open creative builds are Qwen's known weak spot (the snake), and Vanilla is the more open build of the two, so Vanilla legs are where to expect empty endings; the first pass leaves them unmitigated on purpose.

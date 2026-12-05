# FM synthesizer trial: a blind leg builds a synth, with no live audio

The harness for rung 6 of [the pressure ladder](../../project/2026-12-01-post-slice-pressure-ladder.md) (leaf `FwL0Rt`): one blind `claude -p` agent, given only the kit's documents, a task, rules and a checker, builds an FM synthesizer workbench on today's kit and plays it on the workbench page. It is the first slice **without a live audio runner**, since none exists (`.clock("audio")` is S122, and no AudioWorklet host is built). The slice is what runs today: a Dialect with operators and an algorithm as a graph, exponential ADSR envelopes, voices as a state list with oldest-voice stealing, a function that renders samples on demand into a plain array, a view that draws the waveform and a spectrum, knobs bound to operator parameters, and a file action that gives a `.wav`. The sketch is [Ben's](../../project/2026-11-27-workbench-sketches.md) ("FM Synthesizer Synthesizer"); [the feasibility findings](../../project/2026-11-27-sketch-feasibility-findings.md) say what was missing. The leg measures the kit, not the agent, and it is not a game. Modeled on [scripts/lens-trial](../lens-trial/README.md) (frozen) and [scripts/workbench-trial](../workbench-trial/README.md) (frozen): the guards, the brief's shape, the exit codes, the record layout.

**No leg has run.** This is the harness; the main thread runs the legs and writes the findings.

## Run one leg

```sh
scripts/synth-trial/run.sh /private/tmp/<leaf>-synth-sonnet sonnet
SYNTH_BUDGET=6 scripts/synth-trial/run.sh /private/tmp/<leaf>-synth-haiku haiku
SYNTH_SETUP_ONLY=1 scripts/synth-trial/run.sh /private/tmp/<leaf>-setup     # lay the folder out and stop
node scripts/synth-trial/check.js <leg dir>                                  # recheck a hand-in
```

The folder must be fresh, absolute, and outside the repository and `~/.claude`. Never Opus (the dogfood tiers: Sonnet, plus at least one Haiku). Sandbox off (`claude` reads `~/.claude`). The run writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` (one line per checker run: clean or not, codes, violations, gaps, notes, what was measured) and `wall.txt`. Record a leg by hand as the earlier trials did (copy the hand-in, `REPORT.md`, `log.jsonl` and the gzipped transcript under `runs/<date>-<tier>/`); [scripts/lens-trial/metrics.js](../lens-trial/metrics.js) reads a transcript of any leg (untested here), and `run.sh` has no recorder yet.

## What is here

| Path | What |
|---|---|
| `docs/task.md`, `docs/rules.md` | the task (Ben's sketch quoted verbatim; what is not available; the interfaces the checker calls; the sound's definition; what the checker does) and the rules (R1 to R7; R5 is `REPORT.md`'s nine sections). No code block, no control set or frame named |
| `brief.md`, `run.sh`, `setup.js` | the brief (the text each agent gets) and launcher; `setup.js` lays a leg's folder out: `task.md`, `rules.md`, the kit's pages as in the repository under `docs/kit/` (START, API, define, seam, package, run, workbench, panel, view, page, page/host, `docs/*.md`, `define/codes.js`) and `docs/project/` (the view contract draft API.md links), and `check.sh`, `hash.sh`, `wb.sh` (the kit's `wb`, which START.md and API.md call `<kit>/scripts/wb/wb.js`) |
| `check.js`, `checker/` | `node scripts/synth-trial/check.js <leg dir>`, with `SYNTH_TRIAL_LOG` appending a JSON line. Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (stack to the log only), 4 the folder is missing. `checker/leg.js` is the check, `audio.js` the sound rules, `dsp.js` the checker's own DFT, FFT and Bessel functions, `wav.js` a RIFF reader, `load.js` the leg loaded as the page loads it, `rules.js` every number and code |
| `fixtures/leg/`, `fixtures/account.fixture.md` | the reference leg (a `synth` package of 11 files, `workbench.js`) and its account, which `leg-fixture.js` copies in as `REPORT.md` (the file-writing tool refuses that name for a subagent). Written by the harness's builder to test the checker, never a leg's input. Its files start with `// @ts-nocheck` (they import the kit by bare name) |
| `leg-fixture.js`, `test/` | `legWith(edits)` makes a temporary copy of the reference with edits applied and the package hashed again; `test/dsp.test.js` (the tools against closed forms), `prerelease/check.prerelease.js` (the reference clean in every stage; 21 broken copies, each failing with its intended code and no other, and a folder with no package or two, T700; the CLI), `test/setup.test.js` (the folder, its links, blindness, the quote, the numbers, `run.sh`'s guards). `npm test` runs only the first and last |

## What a leg hands in, and what the checker calls

One package folder (any name) with a manifest, `workbench.js` beside it and `REPORT.md`. The checker reads no line of the leg's code except to scan for the network and Node (T715) and for `Math.sin` (a note). It calls: `render.js` at the package's root, `render(record, notes, { frames })` returning a plain array; the Program's `sampleRate` and `voices` params; an Event input `note` with `{ note, velocity, on }` and a state list `voices` of items with a numeric `note`; four examples (`examples/oneOp.js`, `feedback.js`, `fmPair.js`, `fmRewired.js`) whose sound the task defines; a `gives: "file"` action; and a `refusals/cycle.js`. Everything else (the Dialect's vocabulary, the Grammar, the Controls, the views) is the leg's. **The checker judges sound, never text**, with its own reference numbers: the pair's lines are Bessel amplitudes of an index of 1 at 440 Hz and 1,320 Hz (a third operator at 2,860 Hz is chosen so no line of either patch lands on another), read by a direct DFT over one second of the steady note and by a Hann FFT for any line that is not expected.

| Code | Fails when |
|---|---|
| T700 | the folder holds no package folder, or more than one |
| T701 | the package or an example does not load clean (the kit's own diagnostics, as `wb check` prints them) |
| T702 | the manifest lacks one of the four examples |
| T703 | `render.js` is missing or has no `render` function |
| T704 | `render` does not give a plain array of exactly `frames` finite samples in -1 to 1 (0, 1, 129, 300 and 88,200 frames are tried) |
| T705 | two renders differ; rendering 300, 640 or 1,000 frames is not a prefix of rendering two seconds; a render after another patch's differs |
| T706 | the pair's spectrum: a line's amplitude is off by more than 0.01, or a line over 0.004 is where none is expected |
| T707 | the rewired Program's spectrum is not the one its algorithm makes; it is within 0.01 of the pair; or its text differs from the pair's in more than 3 lines |
| T708 | the one-operator envelope's attack peak, sustain peak or release peaks (one and three time constants after the note ends) are off |
| T709 | feedback 1's first four harmonics are not those of the task's recurrence (the checker's own simulation) |
| T710 | `voices + 1` notes in `render`: the oldest still sounds at 1 s, or a newer one is silent |
| T711 | after `voices + 2` note-ons to the run, the `voices` list is not the newest `voices` notes, oldest first (also a refused input) |
| T712 | no `gives: "file"` action; it throws or gives the wrong shape; the file is not a 16-bit PCM WAV (RIFF size, fmt, byte rate, block align, data length), its rate is not the param's, it is silent, clipped, or not 0.25 to 30 s |
| T713 | writing `sampleRate` 22050 back into `fmPair.js` does not halve the file's frames and set its rate |
| T714 | a 2 s render over 2,000 ms or 150 MB of heap growth; an export over 4,000 ms |
| T715 | a file uses `fetch(`, `XMLHttpRequest`, `WebSocket`, `EventSource`, `sendBeacon`, `require(`, `process.`, a `node:` import or `import(` (comments stripped) |
| T716 | fewer than three number Controls with a `to` change the sound when written back at 70% of their range (the kit's own `writeBackAll`, then the edited Program rebuilt) |
| T717 | no view; or no render view's markup holds two traces (a polyline or path of 24 points or more) or a trace and 16 bars, or draws the same picture for two patches |
| T718 | the manifest has no `refusals` entry for `refusals/cycle.js` (the kit then holds it to its code: K012) |
| T719 | the run's state is over 4,000 characters or holds a list of over 64 items after the notes: audio is not state |
| T720 | `workbench.js` is missing or does not build or has no part of the package's Dialect (a clock other than `"none"` is only a note) |
| T730 | `REPORT.md` is missing, or lacks a section of R5 (a heading holding the section's word, with 20 characters under it) |

**Kit gaps** are not failures. Every run prints `kit gap` lines for what the task asks and the kit cannot give today: **G1** live audio (no runner), **G2** the file action (declared, and run by the checker with the kit's `runAction`, but nothing in `kit/page/host` runs a declared action, so the page offers no button: the check greps the host's files for `runAction` and drops the line when one appears; since leaf D8M5Go the Run view's Actions section runs it, so G2 is no longer printed; the artifact's `downloads` refuses a `.wav`, which the page then saves inside a zip, leaf UiS8P9) A gap the leg meets that the checker does not list goes in `REPORT.md`'s Kit gaps section. The checker does not judge: that the picture looks right (a screenshot's job; serve the repository root and open `kit/page/host/index.html?workbench=<url of workbench.js>`), a custom-element view (nothing runs one in Node; the checker says so in a note), live audio, or anything in `REPORT.md` but its sections.

**No wall guard.** The checker calls a leg's `render` and action in its own process, so one that never returns hangs it (a slow one is T714); `wb.js` runs on a thread it can end, and this checker does not yet. Kill it by hand and read the leg's `log.jsonl` for the last run that finished.

## How rendering on demand fits `.clock("none")`

What building the reference found, and the task asks each leg to find out for itself. A workbench with `.clock("none")` makes one instant at 0, where every part steps once, then one instant at each input's stamp ([kit/workbench](../../kit/workbench/README.md), "The clock"). A part with a demand clock (`clock: () => ({ demand: true })`) fits it: the part's state is the **voice list** (a `list(struct, 8)`, 160 characters after 6 notes), the run checks and hashes it at every instant, and a note makes an instant, so 2,000 note instants took 29 ms and 21 MB of heap in the reference. **Samples are not state.** The sound is a pure function of the Program's record and a note list, in a package module (`render.js`), called from the places that have a record:

- a **`declared` value output** of seam `list<f64, 1024>` (a function of the built record, no step of the part): the reference's waveform for its view, which reaches the view as `snapshot.outputs.waveform` (a view cannot read the record, and a state field cannot hold it). It follows the Program, not the notes played, and its list max bounds it;
- a **file action**, which is handed `{ record, state, params, files }`: the Program's phrase as a `.wav`.

What does not fit, by the documented arguments: an action is not handed the run's input log, so "export what I just played" needs the notes kept in a capped state list. And `.clock("audio")` is not built, so the live block clock has nowhere to live (G1).

## What a leg can and cannot reach

A leg's folder holds the task, the rules and the kit's pages, and no reference, no example Program of the thing it builds, and no fixture: `test/setup.test.js` asserts that no three consecutive lines of the reference leg appear in anything a leg is given, that `task.md` and `rules.md` hold no code block, and that the one code file is the kit's table of codes. Two lines in the kit's pages mention a synth in passing (`kit/run/README.md` on demand parts: "a synth voice"; `kit/page/host/README.md`: "a plugin face (an FM synth's: DOM of a fixed shape, no frame)"); neither is a worked example. Blindness is **checked, not enforced**: `check.sh` and `wb.sh` name the repository, so the kit's source, the examples and the other trials' fixtures are a `cat` away. Read a leg's transcript for every path outside its folder before counting it.

## Traps

- **`check.js fixtures/leg` fails T730** → the reference has no `REPORT.md` (the file-writing tool refuses the name for a subagent); the tests copy `fixtures/account.fixture.md` in with `legWith()`. (confirmed 2026-12-01)
- **An edit to a fixture file fails K006 on load** → run `node scripts/pkg/hash.js scripts/synth-trial/fixtures/leg/synth` after editing it; `legWith()` hashes its copies itself. (confirmed 2026-12-01)
- **A broken variant that calls the network is called by the checker** → the checker runs the leg's action and `render`, so put a planted `fetch(` where nothing calls it (T715's test appends an unused export). (confirmed 2026-12-01)
- **T716 lists a knob as unchanged with a reason that starts H011 or H012** → its `to` address is wrong: the address is `arg.<Program's own name>.<slot>#<n>:<argument>.<field>`, built in an `each` from `record.name`; the kit's API.md names addresses only as `<tag>.<slot>#<n>`, so a leg may need `wb show` to find it. (confirmed 2026-12-01)

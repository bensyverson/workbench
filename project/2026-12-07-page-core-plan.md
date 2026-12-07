# Plan: the workbench page in Rust (texts, history, chrome, session, timeline, debugger)

*2026-12-07, session 60, by plan60a for the main thread. Carves leaf `ZmcE7w` ([the migration plan](2026-12-04-rust-core-migration-plan.md), "Views and the page in Rust") into leaves. Inputs: the migration plan's Architecture and its core-size rulings; the READMEs of crates/wb-core, wb-run, wb-ui, wb-abi, wb-wasm and web/; the behavioral references kit/core, kit/page, kit/page/host and kit/debugger (their READMEs); [the core design](2026-11-30-core-design.md); [the timeline design](2026-12-02-timeline-holds-the-program-design.md) and Ben's narrowing of it (2026-12-04); [the run worker findings](2026-12-06-run-worker-findings.md); [the wb-ui plan](2026-12-06-wb-ui-plan.md), whose shape this follows. A plan; nothing here is built.*

## The goal

The workbench page is the product. In JavaScript it is kit/core, kit/page and kit/page/host: 9,740 lines (`wc -l kit/core/*.js kit/page/*.js kit/page/host/*.js`, tests excluded). The Rust page today is a slice that has grown: one `.bench` document in a textarea with the core's undo, the parser's and checker's findings, a function picker with its result, and (leaf `p8UBsO`) a settled file's live views, panels, Controls, devices and Grips on the run worker, with a Grip's release as one undo step. `crates/wb-core` holds 3,643 lines for all of it. Its chrome is hand-placed nodes with fixed ids (`src/page.rs`).

This plan moves the page's decisions into Rust and leaves the browser wiring in `web/`. The JavaScript is a reference for behavior, not code to translate. Port the decisions and the invariants, not the modules.

**Done when** Lens Bench runs in the Rust page with editing, undo, diagnostics and the debugger in the page's own chrome (a dock of tiles). A clocked workbench shows the timeline with scrub and seek. Each kit/core invariant that still applies has a test, and each dropped one is listed with the reason. These are `ZmcE7w`'s two criteria, restated on the last leaf (`close`).

**Served beyond the founding examples.** Lens Bench: one demand-clocked Program with views, Grips and a prescription panel, and later the lens-plus-camera workbench (`cdl9Bs`). The FM synth: a clocked Program with keys, MIDI, audio out and the timeline. The PEG playground: several files, a package edited beside the Program, an action that gives a file. Every leaf names which of these it must serve. None of them is a floor.

## What is in Rust already, and what is missing

| Need (kit/core, kit/page, kit/page/host) | In Rust today | Missing |
|---|---|---|
| The text and its history | `wb_core::model`, `history`: one document, UTF-16 edits, typing groups, IME, a window of lines, a text hash in every frame | several files (the entry and the files it uses), one history across them, steps with an identity, package versions in a step, the package-file rules (read only, CRLF, BOM, the 200,000 byte cap, NUL) |
| Diagnostics | the parser's findings, then the run worker's report, merged in one findings list | kit/core's slots (`host`, `tests`, `load`, `halted`, `run`) and their notify rules; a run's notes and stops |
| The run | the run worker runs the chosen function per settle. `Live::open` starts a fresh `wb_run::Run` per settled job (`crates/wb-wasm/src/lib.rs`, `run_job`), so every settle restarts the run | one run kept across settles: in place (`rebuild_now`) or a new run, all or none; frames forwarded from the page (`wb_run::Driver`); pause and step; a cancel that keeps the run |
| The timeline | wb-run has checkpoints, `rewind(t, Keep\|Drop)`, the later history, rebuilds on the log, `Pacing::None` | the scrubber and transport; the text at T shown in the editor core's history (kit/core: "the timeline holds the text"); writes dropped by a scrub |
| A composed run | `WorkbenchRun` plays a composition headless | its rebuilds, its timeline and a display-driven run (wb-run's README, "The composed run": not built). Lens Bench with the camera needs them (`cdl9Bs`) |
| The chrome | fixed nodes: bar, picker, download, status, editor slot, result, findings, views section | the dock (tiles, tabs, splits, drag, Views menu, narrow layout, persistence), the panes (Editor with its file picker, Diagnostics, Run, Views, Debugger), the status line, the diffing of all of it |
| Key routing | `wb_ui::keys` (the Controls' key map); `web/text-input.js` finds Cmd+Z | whose a key is (kit/page/host's `key-route.js`), decided by the core but applied at once in a keydown handler; the lock overlay; a blur releasing held keys |
| Presets, package files, tests | none | package files in the Editor's picker (roles, read-only reasons), examples opened alone, examples and refusals checked as the Tests row, Download package |
| Downloads | `Request::DOWNLOAD`; `web/host.js` saves through `claude.use("downloads")` or a link and shows a refusal | a refused extension zipped (`wb_package::zip_stored`), decided in Rust; the outcome line beside the button |
| Actions | none (kit/page/host's `runAction` imports JS) | Actions in Bench: VIEWS.md lists them as unspecified ("actions … wait for a user"). Lens Bench's export (COMPLETE.md item 20) and optimizer (item 19) are actions |
| The debugger | `bench_ir::interp::Interp::with_tracer` and the `Tracer` hook (bench-ir's README) | a recorded trace of one call, its step view and the source mark, the call picker, a `wb` verb |
| Audio | MIDI in (`web/device-feed.js`, ABI 8) | audio out: an audio clock (WORKBENCH.md S122: `.audio` is declared and refused), buffers out, an AudioWorklet |

## What is decided already

- **One Rust core, a thin layer** (Ben, 2026-12-04, [delivery decisions](2026-11-23-delivery-decisions.md), "One Rust core"). Whole pipelines run in the wasm and only flat values cross. Trees never cross as objects: the chrome and every view are DOM patches by node id. Every branch in `web/` is about the browser, and `crates/wb-bundle/tests/vocabulary.rs` refuses workbench words there. `web/abi.js` is generated from `wb-abi` ([migration plan](2026-12-04-rust-core-migration-plan.md), "The boundary", "The thin layer").
- **The chrome is computed in Rust as nodes, like a view.** This is the migration plan's decision table. It passed over "chrome written in Bench" until "stage 3 views are mature, as dogfood". Fork A below asks whether that time has come.
- **Typing never waits for a run.** There are two instances of one wasm. The editor core holds text, history, lex, parse and highlight, and never runs a program. The run worker checks, runs and owns the live views ([web/README.md](../web/README.md), "Faults and sync"; [run worker findings](2026-12-06-run-worker-findings.md)).
- **The timeline holds the Program** ([design](2026-12-02-timeline-holds-the-program-design.md)): at any moment on the timeline the page shows what was true then, text included. Undo follows the timeline. An edit from an earlier point discards the later history. A structural edit ends the timeline and the page says so. **Narrowed by Ben (2026-12-04):** a workbench whose clock is `none` (a demand-only Program run alone, such as Lens Bench) has no timeline, scrubber or checkpoints. Undo is its history. Tools never rewind.
- **The page's engine is the IR interpreter with heap frames**, which can pause, step and yield; compiled code runs where the compiler takes it (Ben, 2026-12-04, migration plan, Artifact delivery).
- **Size** (Ben, 2026-12-06, session 59): one module; keep it small; revisit, for example by splitting the editor core's instance from the run worker's, if it grows much beyond 2 MB gzipped. `crates/wb-wasm/SIZE` records 1,930,213 bytes. *(Corrected 2026-12-07, design61: `SIZE` was not raised after the live views. The build at `6e7901b3` measures 1,986,716 bytes, and the design doc projects 2.16 to 2.34 MB for this plan, or 2.22 to 2.54 MB with the GPU tree.)* Every leaf below gives an expected cost and records its measured delta.
- **No lasting JavaScript escape hatch** (AGENTS.md): an action, a renderer or an audio block is Bench, never JS.
- **The in-page agent's tool is a Bench snippet** (Ben, 2026-12-04). That is `KaGZWY`, after this plan; the dock leaves it an Ask pane.
- **Out of this plan:** workbench view cells, stacks and page Controls fill the Workbench pane (`4jWnye`). The pixel debugger's GPU side is `4Czla0`'s; it steps a pixel's CPU form with the call debugger built here. The agent is `KaGZWY`. The Lens Bench rewrite to COMPLETE.md is `cdl9Bs`.

## Design questions, with recommendations

Two are forks for Ben (marked). The design leaf (`design`) settles the rest and records each one, and a leaf may push back with a reason.

### Fork A (Ben): is the chrome Rust, or Bench views?

> **Ruled 2026-12-06 (Ben, session 60): A1.** The chrome is Rust building wb-ui node trees; A3 is parked in `project/backlog.md`. Core size: one module; the first slice projects the total and Ben hears about it past about 2.2 MB gzipped, a point to report, not a hard line (Ben, 2026-12-07).

The migration plan put the chrome in Rust and named Bench views as the later dogfood. Stage 3 has landed: views, panels, Controls and Grips run in the page. AGENTS.md asks for "the kit's own UI language wherever it can serve".

| Option | For | Against |
|---|---|---|
| **A1. Rust builds `wb_ui::dom::DomNode` trees per pane, diffed by wb-ui's `Diff`** (recommended) | one diff engine for chrome and views. No interpreter on the editor core's keystroke path. Natively testable. The chrome can do what views cannot yet: textarea mounting, tab dragging across tiles, menus | the chrome is not written in the kit's own language, so it teaches nothing about Bench's UI |
| A2. The chrome is a kit package of Bench views and panels over a chrome-state record | the biggest dogfood the view language could get. The chrome becomes something an agent could change with the kit's own tools | every chrome event goes through the interpreter in the editor core, which then runs programs. The vocabulary lacks what the dock needs. The page's model would become a Bench value, and its decisions (history, routing) would move into Bench too, or be split |
| A3. Hybrid: the frame in Rust (dock, editor, key routing, status); the Run pane's sections and Diagnostics as Bench panels from a kit package | dogfoods panels on real chrome while keeping the hot path in Rust | two ways to draw chrome; a pane boundary decides which |

**Recommended: A1 now, with A3 parked in the backlog** to be un-parked once the panes are stable. A1 needs no new language features and keeps the editor core free of programs. **A2 would be right** if Ben wants the chrome to prove the view language before anything else. **A3 would be right** if he wants proof on real chrome without paying A2's cost.

### Fork B (Ben): live text, or Apply?

> **Ruled 2026-12-06 (Ben, session 60): B1, live everywhere.**

The JavaScript page had **Apply**: typed text was a draft until applied, and each Apply was one history step and one timeline entry. The Rust slice went live without a ruling. Every edit is in force, and the settled text is checked and run 250 ms after the last key. Under "the timeline holds the Program", live text on a clocked run puts every settled text that builds on the timeline as a rebuild. Passing values such as `0.` and `0` in `0.5` would briefly sound in the FM synth.

| Option | Shape |
|---|---|
| **B1. Live everywhere** (recommended): the settle is the Apply. A text that does not build changes nothing. History steps are typing groups; a timeline entry is each settled text that builds | as built. Matches Grips, which write text live. No draft state to keep, rebase or lose |
| B2. Apply everywhere: drafts, an Apply button, Apply as the history step | the JS page's model and kit/core's "unapplied typing … survives a scrub as a draft". More state, and Grips then write under a draft (`rebaseDraft`) |
| B3. Live where there is no timeline, Apply on a clocked run | each kind gets what suits it. Two editing models in one page |

**Recommended: B1.** It is built, it is simpler, and the settle already guards against half-typed text that does not build. **B3 would be right** if Ben finds that a playing synth reacting to half-typed values is wrong for a performance tool. **B2** if he wants the JavaScript page's model kept whole.

### Settled by the design leaf (each is the plan's recommendation; the designer may differ and must say why)

> **Settled 2026-12-07 (leaf `pM6so3`, design61): [the page core design](2026-12-07-page-core-design.md).** Each of the twelve follows the recommendation below, with these differences. In 2, the editor core keeps the run's **log**, not its record (the hashes are nearly all of a record: 23 MB against 62 bytes for 10 minutes of a block-rate synth), and a rebuild entry is an edit against the previous text. Slices are counted, not timed. The watchdog is 10 s per call. In 6, **no pane host is inside any diff**: the dock moves hosts with `MOVE`, and a tab drag reads drop zones drawn as nodes through `under`. In 7, `FRAMES` replaces the drag's 16 ms timer. In 9, the editor follows the mark to its file, and the tracer is a second instantiation (+18,822 bytes gzipped, measured). The design also lists the wb-abi words for leaf `abi` and fixes the request numbers shared with the GPU leaf `JGHsX5`.

1. **Which instance owns what.** (a, recommended) By state. The editor core owns the texts, history, diagnostics list, dock, Editor pane, Diagnostics pane and status line. The run worker owns the session (run, timeline, live views, Controls, Actions, debugger) and draws the panes about it: the Run pane's transport and sections, Views and Debugger. Each pane's host node is the editor core's, and its contents come from the instance that owns them, with ids from that instance's range (`VIEW_NODE_BASE` already splits the id space; `web/boot.js` already routes by range). (b) The editor core draws everything from data the run worker reports: one drawer, but every run-state change becomes a report with a schema. (c) One instance: typing would wait. Rule out (c).
2. **The session across settles, and cancellation.** Today an edit with a run in flight terminates the run worker, which would lose a run and its timeline. (a, recommended) The run worker keeps one session. A settled text goes to it as a job. The job is checked, then taken in place (`rebuild_now`) or as a new run, all or none, as kit/core's commit point says. Each hook call is bounded by bench-rt's budgets, so a job ends. Long work (playing forward after a scrub, a sweep) runs in slices that yield. The page terminates a worker only on a watchdog (a call past a set wall time). Recovery replays the last record. The editor core keeps the record bytes after each report, so a fresh worker can replay it. (b) Terminate on every edit and replay every time: simple, but the cost grows with the log. (c) A third worker for disposable checks, with the session worker kept: more memory (each instance asks for 25 MB). Recommend (a). Measure replay cost on a long FM log to set the watchdog.
3. **The timeline and the history, across instances.** (a, recommended) Every history step in the editor core has an identity. A rebuild the session logs carries the step id beside its text. When the run moves to a moment (scrub, seek, step, Resume), its frame names the step in force there. The editor core moves its history to that step: the text, `canUndo` and `canRedo` become that moment's. An edit made there is a new step that discards the later steps, as the run discards its later history. (b) The run worker holds the history too: typing waits for it. (c) The editor core mirrors the timeline: two copies of one fact. Recommend (a). A step the editor core no longer holds (a new workbench was opened) is refused, with nothing moved.
4. **Where the timeline UI lives.** In the run worker's part of the Run pane, since the run is the state it shows: the transport row, the scrubber (a native range input; `web/dom.js` already leaves a control alone while a person is in it), and the status line's time. Hidden when the run has no timeline (`Pacing::None`, or a composition's clock `none`).
5. **Key routing, decided by the core and applied at once.** A keydown's `preventDefault` must be decided inside the handler, but the core sits behind a worker. (a, recommended) The core publishes routing as data ahead of time: a mark on each node whose keys are its own (a field, the Ask box, a scrubber's arrow keys), and a table of the key codes the run takes (from `wb_ui::keys::key_targets`). `web/dom.js` applies one fixed rule over the marks and the table (kit/page/host's `forRun` and `runsDefault`, as data) and forwards the key. (b) Always forward and never prevent: arrow keys scroll the page while they play the run. (c) A small synchronous instance on the main thread: a third copy of the wasm. Recommend (a).
6. **The chrome's model and its diff (under A1).** Each pane is a pure function from the instance's state to a `DomNode` tree, diffed against the last one shown by wb-ui's `Diff` with keyed children. Each instance gets an id range per pane, as `View::new` takes. The editor's text layer is not nodes: it keeps its window and spans (`Patch::Editor`). Retire `src/page.rs`'s fixed ids.
7. **The frame loop.** (a, recommended) `requestAnimationFrame` on the main thread posts each frame's wall time to the run worker, with one frame in flight. A frame that arrives while one is out is merged, since `wb_run::Driver` merges frames closer than 1/240 s. The answer carries the views' patches. (b) `requestAnimationFrame` inside the worker: not in every browser. Recommend (a). With no clock (a demand Program), no frame is posted except for a Grip drag's `Timer` request, as today.
8. **Persistence.** The dock's arrangement is kept through a host storage request: the page answers at boot with the stored bytes, and a refused storage access lasts the visit (kit/page/host's `dock-store.js`). It is not logged and not state of the thing built (the timeline design's last row).
9. **The debugger's crossing.** The trace never crosses. The run worker re-runs one call with a recording tracer, keeps the steps, and draws the Debugger pane. The source mark crosses as one request, a file plus a UTF-16 range plus the text hash, which the page hands to the editor core. The editor core paints it as a span kind, or ignores it when the hash is stale (kit/core's `reveal` and selection, reduced to what is needed). Calls to step: a function with no parameters (as the picker lists them), a hook at the current instant (re-run from the state in force, on the IR interpreter whatever engine runs the session; the engine parity bar is why that is honest), and a view's render. The pixel case is `4Czla0`'s and uses this.
10. **Downloads.** The core asks to save. The page reports the outcome back (saved, downloaded, refused with a code). On `rejected_extension` the core answers with a store-only zip of the file, named `<name>.zip` (kit/page/host's Actions rules), and writes the outcome line itself. The core keeps no copy of the platform's allowlist.
11. **Package tests in Bench.** A Bench manifest has `examples` (Programs that must check clean) and `refusals` (`{ module, code }`). kit/page's logged tests with expectations (H006 to H008) were not carried into wb-package. The Tests row is therefore the examples' and refusals' check, each with pass or fail, and **Open** opens an example alone as a preset. A logged expectation waits for a Bench design: a backlog entry, un-parked when a package needs a test of run behavior.
12. **Size.** The rough costs below sum to about +150 to +400 KB gzipped, which takes the core past 2 MB. The largest unknown is the debugger. `Interp` is generic over its `Tracer`, so a recording tracer is a second copy of the interpreter. The alternative is one copy with a run-time tracer, which costs a branch per node in every IR run; compiled code is the hot path, so that may be acceptable. The debugger leaf measures both. The first slice's closing leaf records a projection. If it passes about 2.2 MB, the main thread takes Ben's size ruling back to him with the measured split by instance.

## Which kit/core invariants carry over (the starting triage for criterion `rkz`)

Each leaf tests the rows it owns; `close` audits the whole table into wb-core's README in the shape of wb-run's ("kit/run's invariants here").

| kit/core invariant | Verdict | Leaf |
|---|---|---|
| Lifetimes: texts, history and test results live until another workbench is opened; the run until a text it cannot take in place or a change of package version | kept | `texts`, `session` |
| One history: a step holds the Program's text and each package's version; undo moves both; new package code takes a new run | kept | `texts`, `session` |
| The timeline holds the text; undo steps at T are the edits at or before T; a new run is a new timeline, said | kept for a run with a timeline; none for clock `none` (Ben, 2026-12-04) | `timeline` |
| A scrub drops the writes still waiting (H012, cause timeline) | kept: a commit carries its base hash and the timeline's move count | `timeline` |
| Nothing replaced is heard; of two loads the last asked wins | kept (report tags already drop stale reports) | `session` |
| A release waiting behind an Apply is written onto the text the Apply leaves | changed under B1: there is no Apply; a commit on another text is refused (built: `Session::commit`'s hash) | `session` |
| One commit point: all or none, then the history moves | kept | `session` |
| The refusal list (a version does not load, a text does not build, a part cannot start) | kept; "throws" becomes a trap or a check refusal, and a panic is a bug (fuzz) | `session` |
| In place first; what the run refuses there goes to a new run judging the text whole | kept | `session` |
| A new run refuses a write for a part whose init traps, except one already stopped; undo and redo put back any earlier text | kept | `session` |
| A refused release takes its preview out | kept (`drop_previews` exists) | `session` |
| What throws after the commit point leaves one state and is a `host` problem | dropped: nothing throws in Rust; replaced by "the core never panics" fuzz | `session` |
| A text that does not build keeps the run and the text it had; `unbuilt` only with no run | kept | `session` |
| An open puts the workbench in front and does not reject; a run that cannot be made is `unrunnable` | kept | `session` |
| A listener's throw changes nothing | dropped: no listeners; frames | — |
| Each history step has an identity; the same text again is a new step | kept | `texts` |
| A run starts as opened and stops as the next load starts | kept | `session` |
| `text` moves at the commit point | kept | `session` |
| Notices compare what is held after each call | changed: a frame patches only what changed (wb-core's invariant) | `panes` |
| Package files: roles, read only (manifest, binary, large, missing, packages alone, refused manifest), CRLF and BOM kept, 200,000 bytes, NUL refused, one step however many files, refused with nothing moved | kept, roles re-cut for Bench packages (module, example, refusal, data, other, manifest) | `texts`, `packages` |
| Diagnostics: slot order, a writer writes all and notifies once, the first notify always tells, "differs" by text, no grouping or sorting (the viewer's), the `load` slot describes the text in force | kept | `texts` |
| Tools: `facts`, `act`, `reveal`, H018, H019 | dropped until tools exist; `reveal` survives as the debugger's mark | `debugger` |

## The leaves, in order, and what parallelizes

| Ref | Leaf | Tier | Blocked by | Owns (files) | Size guess (gzipped) |
|---|---|---|---|---|---|
| `forks` | Ben rules on forks A and B | Ben | | delivery decisions, this doc | — |
| `design` | The page core design pass | Opus | | a dated design doc; `project/backlog.md` | — |
| `composed` | wb-run: a composed run's rebuilds, timeline and display frames | Sonnet | | `crates/wb-run/src/workbench*` | +30 to +80 KB once linked |
| `audio-spike` | Spike: audio out from a worker in an artifact and from file:// | Sonnet | | `spike/audio/`, a findings doc | — |
| `abi` | wb-abi: the page core's frame words, one version bump | Sonnet | design | `crates/wb-abi`, `web/abi.js`, `web/dom.js`, `web/host.js` | +2 to +5 KB |
| `texts` | wb-core: several texts, one history, diagnostics slots | Sonnet | design | `crates/wb-core/src/{model,history,texts,diagnostics}.rs`, `session.rs`, wb-wasm exports | +10 to +25 KB |
| `dock` | The dock: tiles, tabs, splits, drag, Views menu, persistence | Sonnet | forks, abi | `crates/wb-core/src/chrome/dock*`, `web/host.css` (dock rules) | +20 to +40 KB |
| `panes` | The panes: Editor bar, Diagnostics, Views, status line | Sonnet | dock, texts | `crates/wb-core/src/chrome/panes*`, retires `src/page.rs`, `web/host.css` | +10 to +25 KB |
| `slice` | First slice: Lens Bench editing in the new chrome | Sonnet | panes | screenshots, a note; review | — |
| `session` | The run worker keeps one session across settles | Opus | design, forks, composed, slice | `crates/wb-core/src/{live,session_run}*`, `run.rs`, wb-wasm run exports, `web/runner.js`, `web/boot.js` | +10 to +30 KB |
| `timeline` | The timeline: transport, scrub, seek, the text at T | Sonnet | session | `crates/wb-core/src/chrome/run_pane*`, `history.rs` (the step link) | +10 to +20 KB |
| `keys` | Key routing: marks, the run's key table, lock and blur | Sonnet | session | `crates/wb-core/src/keys*`, `web/dom.js` (keydown), `web/text-input.js` only if needed | +3 to +8 KB |
| `packages` | Package files, presets, tests and downloads | Sonnet | slice | `crates/wb-core/src/chrome/packages*`, `src/downloads.rs`, `web/host.js` (download outcome) | +10 to +25 KB |
| `debugger` | The debugger: step one call, shown as a pane, and `wb bench trace` | Sonnet | session | `crates/wb-core/src/debugger*`, `crates/wb-commands` (a verb), `crates/bench-ir` only for a recording tracer if it belongs there | +20 to +120 KB (measure) |
| `spec` | Spec: actions and audio out in Bench | Opus | design | `kit/bench/VIEWS.md` or `MODULES.md`, `kit/bench/packages/view` | — |
| `dogfood` | Dogfood: blind legs write actions and an audio voice | main thread; Opus reads | spec | `scripts/bench-page-dogfood/`, a findings doc | — |
| `actions` | Actions in the page | Sonnet | dogfood, session, packages | `crates/bench-check`, `crates/bench-eval` (the entry), `crates/wb-core/src/actions*` | +10 to +20 KB |
| `audio` | Audio out: the audio clock and buffers to an AudioWorklet | Opus | audio-spike, dogfood, session | `crates/wb-run` (an audio pacing), `crates/wb-abi` (its own bump), `web/audio.js` | +5 to +15 KB |
| `close` | Lens Bench and the FM synth in the Rust page; the invariant audit | Sonnet | timeline, keys, debugger, actions, audio | wb-core README, screenshots | — |

**What runs at once.** `design`, `composed` and `audio-spike` start at once and touch disjoint files, and `forks` waits on Ben. After `design`, `abi` and `texts` run together (wb-abi and web/ against wb-core's model). `spec` runs beside all the Rust work. After `slice`, `session` and `packages` run together. After `session`, `timeline`, `keys` and `debugger` run together on separate files. Every leaf adds exports to `crates/wb-wasm/src/lib.rs` and rows to wb-core's README. Those line conflicts are integration notes, not a reason to serialize. Only `abi` and `audio` bump wb-abi's `VERSION`.

> **Corrected 2026-12-07 (design61):** the GPU tree's leaf `JGHsX5` bumps `VERSION` too. It and `abi` follow one another: the first to land bumps to 9, the second to 10, with request numbers fixed by the design doc so that the second only bumps and regenerates. `audio` comes after both.

**The first slice** is `design`, `abi`, `texts`, `dock`, `panes`, `slice`: Lens Bench (`examples/lens-bench-live/lens.bench`), edited with undo and diagnostics in the dock's Editor and Diagnostics panes, its live views in the Views pane. It is single-file, as Lens Bench is today; several texts are tested natively over the playground's files.

**Reviews** (review.md's triggers). `abi` touches a wire format, so review it before `dock` builds on it. Review the first slice as one surface at `slice` (about 1,500 lines). `session` is a runtime contract: give it its own review before `timeline` and `keys` build on it. `audio` touches wb-abi again: review it. The last batch is `timeline`, `keys`, `packages`, `debugger` and `actions`, reviewed by surface before `close`.

**Dogfood** (AGENTS.md: dogfood our designs before locking them in). Package authors will write actions and audio out, so `spec` is followed by blind Sonnet and Haiku legs (never Opus) before `actions` and `audio` build them: Lens Bench's prescription export (non-game), the playground's tree export (non-game), and an FM voice's audio out. The chrome itself is not something agents write against, so it is reviewed by screenshot rather than dogfooded. The debugger's `wb bench trace` verb is used by the legs as a tool, and their friction with it is a finding.

## Decisions this plan makes (passed over, and when the other would be right)

| Call | Passed over | When the other would be right |
|---|---|---|
| A separate `abi` leaf carves every wb-abi word the page core needs at once | each leaf bumping `VERSION` | if the design leaf finds the words cannot be known before the build |
| The first slice stays single-file (Lens Bench as it is); several texts are tested natively | wait for the lens-plus-camera workbench | if `cdl9Bs` lands first |
| `composed` (wb-run) is part of this plan | leave it to `cdl9Bs` | if Lens Bench's rewrite were a single Program |
| The debugger gets a `wb bench trace` verb (library plus thin executable) | page only | never: the CLI is how it is tested natively and how terminal agents use it |
| The Tests row checks examples and refusals; logged test expectations are parked | design Bench package tests now | if a package needs a test of run behavior |
| Actions and audio share one spec leaf and one dogfood run | two of each | if the dogfood shows they need separate rounds |
| The timeline criterion is shown on a clocked workbench (an FM-shaped fixture); Lens Bench shows that it has none | screenshot a timeline on Lens Bench | never: Ben ruled a clock-`none` workbench has no timeline |

## The tasks block

Not yet imported. The integrator imports it under `ZmcE7w` (`job import --dry-run --parent ZmcE7w project/2026-12-07-page-core-plan.md`, then without `--dry-run`), then notes the date and the parent here. After that the tracker is the plan. `ZmcE7w`'s criteria `Vcc` and `rkz` are restated on `close`; mark the parent's when it closes.

```yaml
tasks:
  - title: 'Ben rules on the page''s two forks: chrome in Rust or Bench, and live text or Apply'
    ref: forks
    labels: [decision]
    desc: |
      Why: two choices that shape the whole Rust page are taste, not engineering. The dock and the panes wait on fork A, and the session waits on fork B.

      Fork A, what the chrome is written in. The migration plan put the page chrome in Rust as nodes, and named "chrome written in Bench" as a dogfood for once stage 3 views were mature. Stage 3 has landed. A1 (recommended): Rust builds wb-ui DomNode trees per pane, diffed by wb-ui's Diff. That is one diff engine, keeps the interpreter off the editor core's keystroke path, and is natively testable. A2: the chrome is a kit package of Bench views and panels over a chrome-state record. It is the biggest dogfood of the view language, but every chrome event would go through the interpreter in the editor core, and the vocabulary lacks what a dock needs. A3: a hybrid, with the frame in Rust and the Run pane's sections and Diagnostics as Bench panels. Recommended: A1 now, A3 parked in the backlog.

      Fork B, live text or Apply. The JS page had Apply: typed text was a draft until applied. The Rust slice went live without a ruling: the settled text is in force 250 ms after the last key. Under "the timeline holds the Program", a live text on a clocked run puts every settled text that builds on the timeline, so passing values (0. then 0 on the way to 0.5) briefly play. B1 (recommended): live everywhere, with the settle as the Apply and a text that does not build changing nothing. B2: Apply everywhere, as in JS (drafts, rebasing a Grip's write under a draft). B3: live with no timeline, Apply on a clocked run.

      The options, their costs and when the others would be right: project/2026-12-07-page-core-plan.md, "Fork A" and "Fork B". Record the ruling in project/2026-11-23-delivery-decisions.md and in the plan as a marked block.
    criteria:
      - Ben's ruling on both forks is recorded in project/2026-11-23-delivery-decisions.md and in the plan doc
  - title: 'The page core design pass: ownership, the session, the timeline link, key routing, the chrome''s diff'
    ref: design
    desc: |
      Why: the page's state splits across two instances of one wasm. The editor core (typing, text, history) never runs a program; the run worker runs and owns the live views (web/README.md, "Faults and sync"). Several of kit/core's rules cross that split, so it needs a short design before the builders start, including the wb-abi words every later leaf needs, so that one leaf can add them all.

      What: a dated design doc in project/ that settles, with the option passed over for each, the twelve questions in project/2026-12-07-page-core-plan.md, "Settled by the design leaf". In brief: (1) which instance owns which state and draws which pane (recommended: by state, each pane's host node the editor core's, its contents from the owning instance's id range); (2) one session kept across settles, and how a cancel stops terminating the run worker (recommended: bounded calls, sliced long work, a watchdog, replay from the record the editor core keeps); (3) the timeline and the history linked by step ids (a rebuild carries the step id; a moved run names the step in force; the editor core moves its history there); (4) the timeline UI in the run worker's part of the Run pane; (5) key routing as marks and a key table published ahead, applied at once by web/dom.js (kit/page/host's key-route.js as data); (6) each pane a pure function to a DomNode tree diffed by wb-ui, under fork A1, or what fork A's ruling needs instead; (7) the frame loop (requestAnimationFrame on the main thread, one frame in flight); (8) storage for the dock; (9) the debugger's crossing (the trace stays in the run worker; one mark request crosses); (10) downloads with zip on refusal, decided in Rust; (11) package tests as examples and refusals; (12) the size projection and the 2 MB trigger. Then the list of wb-abi additions (request kinds, events, exports, span kinds) for leaf abi, and any change to the leaves below.

      Already decided (restate, do not reopen): whole pipelines in the wasm, only flat values cross, no workbench word in web/, typing never waits for a run, the timeline holds the Program, and a clock-none workbench has no timeline (Ben, 2026-12-04; project/2026-12-02-timeline-holds-the-program-design.md). The kit/core README is the behavioral reference; port decisions, not code. Stop for Ben only at a philosophical fork; forks A and B are already his (leaf forks).

      Seams: a design doc only, plus project/backlog.md for what is parked (chrome as Bench panels, A3; logged package tests). Measure what a question needs: the cost of a replay of a long FM-shaped log (wb-run's tests/parity fixtures) for the watchdog, and a one-off build with a second Interp tracer instantiation for the size.

      Serves Lens Bench (demand clock, no timeline), the FM synth (clocked, keys, audio) and the playground (several files). Tier: Opus.
    criteria:
      - A dated design doc settles each of the plan's twelve questions with the option passed over, and lists the wb-abi additions leaf abi makes
      - The replay cost of a long log and the cost of a second tracer instantiation are measured and recorded with the command that reproduces them
  - title: 'wb-run: a composed run''s rebuilds, timeline and display frames'
    ref: composed
    desc: |
      Why: a workbench file's session needs what a single Program's run already has. wb-run's README ("The composed run") lists rebuilds and frames in a composed log, a rewind or timeline of a composition, re-planning on a rebuild and a display-driven run as not built. Lens Bench with the virtual camera (leaf cdl9Bs) and the survey (4jWnye) are workbench files, and the page's session (leaf session) takes edits to them.

      What: in crates/wb-run, for WorkbenchRun: a rebuild from a new workbench text, all or none. The file is checked and composed again. When the composed record keeps the same parts and wires, each part is rebuilt in place at one stamp (each part's rebuild_now), the log carries the text, and a replay rebuilds. When the composition changed, the answer says it cannot be taken in place, and the caller starts a new run: a structural edit ends the timeline, per the timeline design's stage 1. Then checkpoints and rewind with the later history over a composition (kit/run's rules, as the single run's timeline.rs holds them), and Pacing::Display through the Driver. A composition whose clock is none takes no checkpoint after the start's.

      Already decided: wb-run's single-Program decisions stand and are the model (Rebuilds, The driver, The composed run). A structural edit is a new run. kit/run's README is the reference. Zero crates. Nothing observable depends on HashMap order.

      Seams: crates/wb-run/src/workbench.rs and src/workbench/ only. Its tests: a seeded property over composed logs with rebuilds and rewinds that replay, as tests/it/timeline.rs and rebuild.rs do for one Program, on the designed camera and survey fixtures (tests/composed/). Out of scope: anything in wb-core or the page (leaf session).

      Serves the designed camera (Lens Bench plus the virtual camera) and the survey. Tier: Sonnet. Expected size once the page links it: +30 to +80 KB gzipped; measure when session links it.
    criteria:
      - A composed run takes an edit that keeps its parts and wires in place, and replays, shown by tests on the designed camera
      - A composed run rewinds with the later history kept or dropped, and a seeded property of chunked runs, rewinds and rebuilds replays, shown by tests
      - Pacing::Display drives a composed run through the Driver, shown by tests
  - title: 'Spike: audio out from a worker, in a published artifact and from file://'
    ref: audio-spike
    desc: |
      Why: the FM synth needs sound. The run is in a worker, an AudioContext lives on the main thread, and a published artifact's sandbox and file:// may refuse an AudioWorklet module from a blob or data URL. What works decides the audio leaf's design.

      Question: in a published artifact and in a downloaded single file opened from file://, can the page start an AudioWorklet (module from a blob URL, a data URL, or inline), after a user gesture? Can blocks of samples rendered in a worker reach it at 128-sample quanta without underrun, posted through the main thread to the worklet's port? A SharedArrayBuffer ring needs cross-origin isolation, so check whether it is available, and expect it not to be. What is the latency from a key to sound? Fallback: AudioBufferSourceNode scheduling from the main thread, and its glitches. A wasm instance inside the worklet (the run in the audio thread) is the third option to weigh. Effort: one short session; throwaway code under spike/audio/.

      What each answer changes: worklet allowed everywhere: leaf audio feeds a worklet from the run worker's blocks. Worklet refused in an artifact: scheduled buffers, with a larger lead. Neither: audio waits, and Ben hears why. Record in a dated doc in project/ with the numbers and the browsers tried (WebKit by sleepy; say where a real browser was not available).

      Serves the FM synth. Tier: Sonnet.
    criteria:
      - A dated findings doc records each way tried, in an artifact and from file://, with latency and underruns measured, and recommends one
  - title: 'wb-abi: the page core''s frame words, in one version bump'
    ref: abi
    blockedBy: [design]
    desc: |
      Why: every later leaf needs a word or two at the boundary: storage for the dock, the source mark, the key routing table, a download's outcome, forwarded frames. If each leaf bumped VERSION and regenerated web/abi.js, every pair of parallel leaves would conflict. This leaf adds them all once, with the thin layer's generic handling, so the leaves after it touch only Rust and their own exports.

      What: the additions the design doc lists (expected: a storage request and its boot-time answer; a mark request naming a file, a UTF-16 range and a text hash, forwarded by the page from the run worker to the editor core; the key routing marks and key table; a download outcome reported back; a frame forwarded with its wall time; a span kind for the mark), in crates/wb-abi/src/schema.rs with VERSION bumped once and web/abi.js regenerated (cargo run -p wb-abi --example gen_abi > web/abi.js). Then the generic thin-layer handling: web/host.js storage (guarded: an artifact may refuse localStorage at the access, a read or a write; the arrangement then lasts the visit), web/dom.js keeping a routing mark and applying the key table in its keydown handler (every branch about the browser, no workbench word), web/boot.js forwarding the mark and frames by instance. Stub core exports answer nothing until their leaves fill them.

      Already decided: one definition in wb-abi with web/abi.js generated; the staleness test; crates/wb-bundle/tests/vocabulary.rs refuses workbench words in web/; a frame's size follows what changed.

      Seams: crates/wb-abi, web/abi.js, web/dom.js, web/host.js, web/boot.js, web/test/. Out of scope: audio's words (leaf audio bumps again once the spike decides); any decision in the core.

      Serves every workbench. Tier: Sonnet. Expected size: +2 to +5 KB gzipped. A wire format: review before dock builds on it (project/agents/review.md).
    criteria:
      - Each addition the design doc lists is in wb-abi with VERSION bumped once, and web/abi.js's staleness test passes
      - web/ tests over a fake DOM show storage refused at each access lasting the visit, a routing mark and key table applied in keydown, and a mark forwarded from the run worker to the editor core
      - The vocabulary test passes with no workbench word in web/
  - title: 'wb-core: several texts, one history across them, and kit/core''s diagnostics slots'
    ref: texts
    blockedBy: [design]
    desc: |
      Why: a workbench is more than one file. The Program (a workbench file, or a package's example opened alone) uses package files, and kit/core's rule is one history: a step holds the Program's text and each package's version, and undo moves both. The Rust session holds one document (crates/wb-core: model.rs, history.rs, session.rs). The diagnostics are one merged findings list, where kit/core has slots with notify rules.

      What: in crates/wb-core, the open workbench as a set of texts: the entry and every file it uses, each with its own model (text, window, spans), one shown at a time, and one history whose steps have an identity and name the files they changed. A step that changes a package file marks itself as new package code, which takes a new run (leaf session acts on it). The package-file rules of kit/core's README (Package files, Editing), re-cut for a Bench package: roles (module, example, refusal, data, other, manifest; the manifest last), read only with the reason (the manifest, binary, over 200,000 bytes, missing, every file when no Program is open, every file of a package whose manifest is refused), CRLF and BOM kept, a draft equal but for line endings is no step, NUL and over-size refused. Load several texts through one export (the page's documents, and later an upload or a bundle). Diagnostics as kit/core's slots (host, tests, load, halted, run, in that order; a page slot only if the design keeps one): a writer writes all and notifies once, the first notify always tells, "differs" compares entries' text in order, nothing groups or sorts, and the load slot describes the text in force. The parser's findings and the run worker's report write their own slots.

      Already decided: replacing the document clears the history; a composition is one step (WebKit's commit order included); every frame carries the text hash; frames carry the window only. These are wb-core's invariants and keep their tests. Under fork B1, a history step is a typing group, and there is no draft. If Ben rules B2 or B3, this leaf gains drafts. kit/core's invariants rows for this leaf are in the plan's triage table.

      Seams: crates/wb-core/src/model.rs, history.rs, a new texts.rs and diagnostics.rs, session.rs, and crates/wb-wasm exports for loading several texts and choosing the shown one. Out of scope: drawing the file picker (leaf panes and packages), runs (leaf session), the timeline link (leaf timeline).

      Serves the playground (a grammar package edited beside the Program: tested natively over its files) and Lens Bench (one file, unchanged behavior). Tier: Sonnet. Expected size: +10 to +25 KB gzipped.
    criteria:
      - Each kit/core invariant this leaf owns in the plan's triage (one history, step identity, the package-file rules, the diagnostics slots) has a test, red first
      - Undo and redo across two files move each file's text and the shown file, shown by a test over the playground's files
      - The existing wb-core and web/ tests pass unchanged for a single file
  - title: 'The dock: tiles, tabs, splits, dragging, the Views menu and persistence, as nodes'
    ref: dock
    blockedBy: [forks, abi]
    desc: |
      Why: every pane of the page is a view in tiles a person arranges (kit/page/host/README.md, "The dock"). The Rust page has a fixed bar and side panel. The dock is the frame every later pane mounts in.

      What: under fork A1 (else as the ruling says), in crates/wb-core/src/chrome/: the dock model as pure data, ported from kit/page/host's dock-model.js by behavior. That means tiles and splits, move a view, split with, close, toggle (a Views-menu choice), view choices, activate, resize (no child under 6%), normalize (collapse single-child and same-direction splits, drop empty tiles and unknown views, open a view the layout has neither open nor closed in the first tile), and serialize and deserialize, falling back to the default on garbage. It names no view: the caller passes the known pane ids, so the Ask pane (KaGZWY) and the Workbench pane (4jWnye) join later with no change here. Then its drawing as a DomNode tree diffed by wb-ui's Diff (tab strips with the Views button ending each, gutters with role=separator taking arrow keys, the empty dock's larger Views button, the one-column layout at 900 px or less). Then dragging: a tab moves after 5 px; onto a strip it is inserted, onto the middle of a body it joins as a tab, onto the outer 22% of a body it splits that side. The core decides the drop from the pointer's point and the boxes the page reports. Persistence through the storage request (leaf abi), not logged. Each pane's host node is an editor-core node; what fills it may come from either instance (the design doc's ownership table).

      Already decided: the dock names no view; a closed view is not destroyed (its host waits, as kit/page/host's #dock-stash does, so a custom element or a textarea keeps its state); the arrangement is not state of the thing built.

      Seams: crates/wb-core/src/chrome/dock*.rs (new), web/host.css (the dock's static rules), the wb-core README. Out of scope: what each pane shows (leaf panes and later leaves).

      Serves Lens Bench (Editor, Views, Diagnostics, Run) and the FM synth (a Run pane with transport). Tier: Sonnet. Expected size: +20 to +40 KB gzipped.
    criteria:
      - Each dock-model behavior above has a native test (move, split, close, toggle, resize floor, normalize, serialize round trip, garbage falls back), red first
      - A drag of a tab onto a strip, a body's middle and a body's edge gives the three outcomes, shown by tests over reported boxes
      - A refused storage leaves the arrangement for the visit, shown by a web/ test
  - title: 'The panes: the Editor and its bar, Diagnostics, Views and the status line'
    ref: panes
    blockedBy: [dock, texts]
    desc: |
      Why: the first slice is Lens Bench edited with undo and diagnostics in the page's own chrome. These are the panes it needs. Each is the editor core's or the run worker's as the design doc's ownership table says.

      What: the Editor pane (the textarea mount, Patch::Editor, as today; a bar with the shown file's name, a file picker over the texts leaf's set, Undo and Redo buttons that do what Cmd+Z and Cmd+Shift+Z do, Download page). The Diagnostics pane: the slots' one list with line and column, a click revealing the line in the editor, the tab carrying the count. The Views pane: today's live views section (chooser and host, run worker ids) moved into a tile unchanged. The status line: the text's state and, from the run worker, the run's. Each pane is a function of its instance's state to a DomNode tree, diffed by wb-ui's Diff, so a frame patches only what changed (wb-core's invariant). Retire src/page.rs's fixed ids and the side panel. The result of a chosen function stays available, as a pane or inside Views (the builder's call; say which).

      Already decided: no workbench vocabulary (wb-core's invariant: the picker lists functions with no parameters; results are chosen by a value's shape); the findings from the checker vanish on the next keystroke and return at the settle (wb-core's Trap, by design); typing never waits for a run.

      Seams: crates/wb-core/src/chrome/panes*.rs (new), session.rs wiring, crates/wb-core/src/page.rs (retired), web/host.css. Out of scope: the Run pane's transport (leaf timeline), package files' roles and presets (leaf packages), key routing beyond what exists (leaf keys).

      Serves Lens Bench and the playground. Tier: Sonnet. Expected size: +10 to +25 KB gzipped.
    criteria:
      - Each pane's frames patch only what changed between two states, shown by native tests over the panes' trees
      - The existing web/ boundary tests (edits, undo, IME, live views, panels, Grip commit) pass against the new chrome
  - title: 'First slice: Lens Bench edited with undo and diagnostics in the Rust page''s chrome'
    ref: slice
    blockedBy: [panes]
    desc: |
      Why: the first evidence that the chrome holds before the session, timeline and debugger build on it, and a natural review point.

      What: build the page (wb bundle with examples/lens-bench-live/lens.bench; rebuild wb-cli first, since wb bundle embeds web/ at build time) and take screenshots in WebKit (sleepy) from file://. They show the dock with Editor, Views and Diagnostics; an edit that breaks the file with its diagnostic in place and in the list; Undo taking it back; a Grip drag and its commit in the editor. Publish or republish the page as an artifact and screenshot it if a viewer is available; else say so. Measure the gzipped wasm (cargo build --release --target wasm32-unknown-unknown -p wb-wasm, then gzip -9 -c), raise crates/wb-wasm/SIZE if needed, and project the rest of the plan's leaves. If the projection passes about 2.2 MB, write a note asking the main thread to take the size ruling back to Ben (migration plan, "Ruled again 2026-12-06"), with the measured split by crate. Then the main thread dispatches a review of abi, texts, dock and panes as one surface (project/agents/review.md).

      Serves Lens Bench. Tier: Sonnet.
    criteria:
      - Screenshots from file:// show Lens Bench edited, a diagnostic in place and in the Diagnostics pane, Undo taking it back, and a Grip commit, in the dock
      - The size and the projection are recorded in a note with the command that reproduces them
  - title: 'The session: the run worker keeps one run across settles, all or none, and is not terminated by an edit'
    ref: session
    blockedBy: [design, forks, composed, slice]
    desc: |
      Why: kit/core's run lives until a text it cannot take in place. Today crates/wb-wasm's run_job opens a fresh Live and a fresh wb_run::Run on every settled job, and an edit with a run in flight terminates the run worker (web/README.md, "Faults and sync"). With no run kept there is no timeline, no state carried across an edit, and no Controls' state across a settle. This leaf is the heart of the page core and a runtime contract.

      What: the run worker holds one session: the run (a Program's Run, or a WorkbenchRun for a workbench file, leaf composed), its live views and their Controls. A settled text arrives as a job tagged with the editor core's history step id. It is checked, then taken in place (rebuild_now; for a composition, composed's in-place rebuild) or, when the run refuses it there, judged whole as a new run: accepted with a note that the timeline restarted, or refused with nothing moved. New package code always starts a new run (kit/core's one history). kit/core's commit point, refusals, "a text that does not build keeps the run", "nothing replaced is heard" and the init-trap rules hold as the plan's triage table lists them. The frame loop: frames forwarded from requestAnimationFrame on the main thread with one in flight drive wb_run::Driver (pause, resume, step), and a run with no clock gets none. Cancellation per the design doc: no termination for an ordinary edit; long work runs in slices; a watchdog terminates a call past its wall time, and a fresh worker replays the last record the editor core kept. The run's notes and stop write the run and halted slots.

      Already decided: typing never waits for a run; whole pipelines in the wasm; a panic is a bug, and the page restarts a dead core with the text kept (at most twice in 10 s); under fork B1 every settled text that builds is in force. kit/core's README and the design doc are the contract; quote them in the tests' names.

      Seams: crates/wb-core/src/live.rs and live_host.rs (the Live becomes the session's, not the job's), run.rs, a new session_run module (the builder's name), crates/wb-wasm run exports, web/runner.js, web/boot.js (the frame loop and the watchdog). Out of scope: the transport UI (leaf timeline), keys (leaf keys).

      Serves Lens Bench (demand: each edit is in force, no frames) and the FM synth (a tick Program: frames, pause, step, state kept across an edit; wb-run's FM-shaped fixtures). Tier: Opus. Expected size: +10 to +30 KB gzipped, plus composed's once linked; record the delta. Review before timeline and keys build on it.
    criteria:
      - An edit taken in place keeps the run's state, one it refuses starts a new run with the note, and one that does not build changes nothing, shown by native tests over the session on an FM-shaped fixture and Lens Bench
      - Each kit/core invariant the plan's triage gives this leaf has a test, or is listed as dropped with why
      - An edit while a run is in flight does not terminate the run worker, and a watchdog's termination recovers the run by replay, shown by web/ boundary tests
      - The core never panics on a fuzzed sequence of edits, settles, frames and refusals, shown by a seeded test
  - title: 'The timeline: transport, scrub and seek, and the text at T in the editor'
    ref: timeline
    blockedBy: [session]
    desc: |
      Why: the timeline holds the Program (project/2026-12-02-timeline-holds-the-program-design.md). Scrubbing back shows that moment's text, values and run state. Undo follows the timeline. A scrub drops the writes still waiting. A workbench with clock none has no timeline at all (Ben, 2026-12-04).

      What: in the run worker's part of the Run pane, the transport row (Pause, Step one instant, Resume) and a scrubber whose top is the later history's end, else T. A move back rewinds with the later history kept (wb_run's rewind Keep), and forward or Resume plays it again, text edits included. When the run moves to a moment with another text, the frame names the history step in force there, and the editor core moves its history to it: the text, canUndo and canRedo are that moment's (the design doc's step link). An edit, a Control's input or a Grip made there discards the later history before it is logged, and only when the run would take it (kit/page's "a person's input from an earlier point discards the later history"). A scrub or seek drops every write asked for before it and not yet in force. The commit carries its base hash and the timeline's move count, and a dropped write is listed as a warning naming what was dropped (kit/core's H012 with cause timeline). A Grip drag in flight is cancelled through the log first. The status line says T in seconds, or "after N inputs" for a run whose T moves a millisecond per input. A paused run with an input waiting says so. No transport or scrubber for a run with no timeline.

      Already decided: the later history holds every rebuild, previews too; a structural edit ends the timeline and the page says so; tools never rewind; unapplied typing does not exist under fork B1.

      Seams: crates/wb-core/src/chrome/run_pane*.rs (new), history.rs (moving to a step by id), the session's rewind calls. Out of scope: a composition's display run (composed and session give it).

      Serves the FM synth (a tick fixture with a timeline) and Lens Bench (demand clock: shows no transport). Tier: Sonnet. Expected size: +10 to +20 KB gzipped.
    criteria:
      - A scrub back to before an edit shows that edit's earlier text in the editor, and an undo there is a new edit that discards the later history, shown by native tests across both instances' calls
      - A write asked before a scrub and not in force is dropped and listed, shown by a test
      - A clock-none run shows no transport, shown by a test and a screenshot of Lens Bench; a tick fixture's scrub is shown by a screenshot
  - title: 'Key routing: whose a key is, decided in the core and applied at once'
    ref: keys
    blockedBy: [session]
    desc: |
      Why: a key goes to a field, to the page's widgets or to the run, and its preventDefault must be decided inside the keydown handler while the core is in a worker. kit/page/host's key-route.js and kit/page's keys are the reference: a key let go always goes to the run; one pressed in a field other than a slider, or in an element that keeps its own keys, does not; arrow keys pressed on the scrubber are the scrubber's.

      What: the core publishes routing as data through leaf abi's words: a mark on each node whose keys are its own (from the panes and views it draws) and the table of codes the run takes (wb_ui::keys::key_targets over the session's Controls). web/dom.js applies one fixed rule over them and forwards the key with the focused node's id. The run's side: a page whose Controls take keys starts locked behind a "Click to start" overlay (the one gesture unlocks; kit/page's rule that a Control with only MIDI, gamepad or latency also locks, noted in p8UBsO by rev58b), and a window blur releases every held Control (wb_ui::keys::KeyState) with the later history kept. Cmd/Ctrl+Z stays web/text-input.js's in the editor and becomes the editor core's undo elsewhere on the page.

      Already decided: no workbench word in web/; a key let go always reaches the run.

      Seams: crates/wb-core/src/keys*.rs (new), web/dom.js's keydown path, web/text-input.js only if needed. Out of scope: the dock's gutter keys (dock owns them).

      Serves the FM synth (keys play notes) and the playground (a text field keeps its keys). Tier: Sonnet. Expected size: +3 to +8 KB gzipped.
    criteria:
      - Each routing rule of key-route.js has a native test over marks and a web/ test of preventDefault in keydown
      - A blur releases a held key's Control and a locked page unlocks on its first gesture, shown by tests
  - title: 'Package files, presets, tests and downloads'
    ref: packages
    blockedBy: [slice]
    desc: |
      Why: a person reads and edits a package beside the Program, opens a package's examples as starting points (Lens Bench's five starting designs, COMPLETE.md item 18, are examples), sees whether the package's examples and refusals still hold, and downloads a package. Downloads in an artifact go through claude.use("downloads"), which takes only an allowlist of extensions.

      What: in the Editor pane's file picker, the Program first, then each package's files grouped by package (headed by label when two packages share a name), each with its role and, when read only, why (the texts leaf's rules). In the Run pane: Presets (each package's examples, opened alone as the Program; a demand-only example has no timeline), and Tests: each example checked clean and each refusal refused with its code, pass or fail, Open on an example. Run in the run worker in slices, cancelled by opening another workbench, dropped by a change of package version. Download package as wb-package's bundle. Downloads decided in Rust: the page reports each save's outcome; on rejected_extension the core offers the file again as the one entry of a store-only zip named <name>.zip (wb_package::zip_stored), and a refused .zip is not wrapped again. The line beside the button says saved or downloaded with the size, or why not. The core keeps no copy of the allowlist.

      Already decided: kit/page's logged test expectations (H006 to H008) are not carried into Bench packages (wb-package's README); the Tests row is the examples' and refusals' check (plan, question 11; a backlog entry parks logged tests).

      Seams: crates/wb-core/src/chrome/packages*.rs, a new src/downloads.rs, web/host.js (reporting the save outcome through leaf abi's word). Out of scope: Actions (leaf actions uses downloads).

      Serves Lens Bench (starting designs) and the playground (a grammar package edited and downloaded). Tier: Sonnet. Expected size: +10 to +25 KB gzipped.
    criteria:
      - A rejected_extension outcome is answered with a store-only zip whose bytes match wb-package's zip, and a refused .zip is not wrapped again, shown by tests
      - Presets open an example alone and the Tests row lists each example and refusal with pass or fail, shown by native tests over a package fixture
  - title: 'The debugger: step one call, shown as a pane, and wb bench trace'
    ref: debugger
    blockedBy: [session]
    desc: |
      Why: kit/debugger lets a person step one pixel of a shader through its CPU form. The Rust core's IR interpreter has a per-node trace hook (bench_ir::interp::Interp::with_tracer, the Tracer trait and Event in bench-ir's README), so any call can be stepped, not only a pixel.

      What: a library in wb-core that runs one call on the IR interpreter with a recording tracer and keeps its steps (kit/debugger's Step: the function, span, source text, line and column, kind, value shown by its type, depth), capped at a stated count with the cap said. The calls: a function with no parameters (as the picker lists them), a hook at the current instant re-run from the state in force (whatever engine the session runs, the IR interpreter steps it; the engine parity bar makes that honest), and a view's render. The Debugger pane in the run worker's range: the call picker, Prev, Next, a slider and the arrow keys, the step table and steps grouped by line. The current step's span is marked in the editor through leaf abi's mark request, ignored when the text hash is stale. Then `wb bench trace <file> <function> [<json args>]` in wb-commands, printing the steps as rows (project/agents/cli-design.md), so the debugger is tested natively and terminal agents can use it. Measure the size of a second Interp instantiation against a run-time tracer, choose, and record both.

      Already decided: the trace never crosses the boundary, only the pane's patches and the mark; a branch not taken has no steps. The pixel entry is 4Czla0's and uses this library once gpu lambdas have a CPU form. Tell 4Czla0's builder where it is.

      Seams: crates/wb-core/src/debugger*.rs (new), crates/wb-commands (the verb) and crates/wb-cli tests, crates/bench-ir only if a recording tracer belongs beside the trait. Out of scope: GPU readback comparison (4Czla0).

      Serves Lens Bench (trace one ray through the surfaces) and the FM synth (one sample of a voice). Tier: Sonnet. Expected size: +20 to +120 KB gzipped, depending on the tracer choice; record it.
    criteria:
      - A traced call's steps carry spans inside their function's source and values equal to the untraced run's, and a branch not taken has no steps, shown by tests
      - wb bench trace prints the steps of a corpus function with the house exit codes, shown by CLI tests
      - The Debugger pane steps a Lens Bench ray with its span marked in the editor, shown by a screenshot
  - title: 'Spec: actions and audio out in Bench'
    ref: spec
    blockedBy: [design]
    desc: |
      Why: VIEWS.md lists actions as unspecified ("an actions entry that runs a package function on the Program and gives a file or edits"), and WORKBENCH.md declares an audio clock and refuses it (S122). Lens Bench's export and optimizer (COMPLETE.md items 19 and 20) are actions. The FM synth needs audio out. Both are surfaces package authors write against, so they are specified, then dogfooded, then built (AGENTS.md: dogfood our own designs).

      What: in kit/bench (VIEWS.md, MODULES.md or WORKBENCH.md, the writer's call), rules with ids for: (1) an action, a Bench function on the Program, its state and params as the run holds them now, that gives a file (a name, a type, text or bytes) or edits (key-path writes, one undo step, refused if the text moved while it ran), with progress and cancel if the writer finds them needed, and what an action cannot read (the run's input log, another part). (2) Audio out: the .audio clock (its rate and block size, how T advances by blocks, what replay means when the device pulls), an output whose type the page plays (a block of f32 samples per step, mono or channels), and how MIDI in reaches a step (it already does as events; restate). Keep JS out entirely: an action and an audio block are Bench, never JS (AGENTS.md). Read the audio spike's findings if they exist and say what in them constrains the spec. List every spot that is ambiguous to an implementer. Placeholders, not examples, in anything a leg reads.

      Seams: kit/bench docs, kit/bench/packages/view if actions sit in the ui block, project/backlog.md. Out of scope: the checker and the page (leaves actions and audio).

      Serves Lens Bench (CSV and .zmx export, an optimizer's edits), the playground (export a parse tree) and the FM synth (audio out). Tier: Opus.
    criteria:
      - Every rule for actions and audio out has an id in the spec, and each ambiguous spot is settled in the text or flagged
  - title: 'Dogfood: blind legs write actions and an audio voice'
    ref: dogfood
    blockedBy: [spec]
    desc: |
      Why: the dogfood ruling (AGENTS.md). Fresh agents use the actions and audio spec before it freezes, and at least one leg is not a game. Their difficulty is feedback on the design.

      What: a kit under scripts/bench-page-dogfood/ in the shape of the stage 3 and stage 4 kits (scripts/bench-view-dogfood, scripts/bench-wb-dogfood): kit/bench's docs (not kit/START.md or kit/API.md, which teach the retired JS kit), the tasks, a strict rule set and a check.sh running the native wb (wb bench check; wb bench trace is available as a tool). Three tasks: Lens Bench's prescription export as CSV (non-game), the playground's parse tree export (non-game), an FM voice's audio out. Sonnet and Haiku legs, never Opus. Read by hand as design research: a leg's guess is friction in our context, not a spec (project/dogfooding.md). Change the spec, not the legs, and rerun if the change is large. Findings in a dated doc in project/.

      Seams: scripts/bench-page-dogfood/ (new), the findings doc, the spec docs. The main thread dispatches the legs; an Opus reader writes the findings.

      Serves Lens Bench, the playground and the FM synth. Tier: main thread dispatches; Opus reads.
    criteria:
      - A findings doc records each leg's difficulty, guesses and misleading messages, and what changed in the spec
  - title: 'Actions in the page: a package function gives a file or edits'
    ref: actions
    blockedBy: [dogfood, session, packages]
    desc: |
      Why: Lens Bench's export and optimizer are actions (COMPLETE.md items 19 and 20); kit/page/host's Actions section is the behavior to keep (one button per action, progress and cancel, a file saved or edits written as one undo step, failures beside the button, not in the diagnostics list).

      What: the actions entry in crates/bench-check and crates/bench-eval as the spec and the dogfood's changes say, each rule with a passing and a refusing test. In the page, the Actions section of the Run pane (run worker): a button per action of each part, labeled by package and action, with the part when two share it, shown only when the workbench has any. It runs on the session's state as the run holds it now, in slices with progress and Cancel. A file goes to the downloads of leaf packages, zipped when refused. Edits go back to the editor core as one undo step, refused if the text moved while the action ran, with the refusal's code beside the button. Opening another workbench cancels what runs.

      Already decided: no JS: an action is Bench (AGENTS.md); the platform's refusal decides a zip, not a list the kit keeps.

      Seams: crates/bench-check, crates/bench-eval (the entry), crates/wb-core/src/actions*.rs (new), the Run pane. Out of scope: an optimizer itself (cdl9Bs writes Lens Bench's).

      Serves Lens Bench (export CSV) and the playground (export a tree). Tier: Sonnet. Expected size: +10 to +20 KB gzipped.
    criteria:
      - Each action rule in the spec has a passing and a refusing test
      - An action's file is saved, zipped when refused, and an action's edits are one undo step refused when the text moved, shown by tests
  - title: 'Audio out: the audio clock, sample blocks and an AudioWorklet'
    ref: audio
    blockedBy: [audio-spike, dogfood, session]
    desc: |
      Why: the FM synth makes sound. MIDI in already reaches a Program as events (web/device-feed.js, ABI 8); sound out does not exist.

      What: as the spec and the audio spike decide. Expected: an audio pacing in wb-run, where T advances by blocks on the device's demand, the log records what replay needs, and replay is deterministic. The step's audio output is read as f32 blocks. wb-abi gets an audio section or request (its own VERSION bump and web/abi.js regenerated), and web/audio.js runs the AudioWorklet (or the spike's fallback), started on the page's first gesture, with every branch about the browser. Underruns are counted and shown in the status line, never silent. The composition's S122 is lifted only for what is built.

      Already decided: the run is in the run worker; typing never waits; no workbench word in web/; an audio block is Bench, never JS.

      Seams: crates/wb-run (an audio pacing), crates/wb-abi and web/abi.js, web/audio.js (new), crates/wb-core (the session's audio path), crates/wb-workbench (S122) if a composition's audio clock is built. A runtime contract and a wire format: review it.

      Serves the FM synth. Tier: Opus. Expected size: +5 to +15 KB gzipped.
    criteria:
      - A seeded audio run replays with the same hashes, natively and in wasm, shown by tests
      - The FM fixture plays in the page from file:// with underruns counted, shown by a recording or the counters in a screenshot
  - title: 'Lens Bench and the FM synth in the Rust page, and the kit/core invariant audit'
    ref: close
    blockedBy: [timeline, keys, debugger, actions, audio]
    desc: |
      Why: ZmcE7w's definition of done. Its criteria Vcc (Lens Bench runs in the Rust page with editing, undo, diagnostics, timeline and debugger) and rkz (each still-applicable kit/core invariant has a test) are restated here. Vcc's "timeline" is shown on a clocked workbench, since Ben ruled a clock-none workbench such as Lens Bench has none (2026-12-04).

      What: the published page and the downloaded file from file://, with screenshots of Lens Bench edited, undone, with a diagnostic, a Grip commit, Download package and the debugger stepping a ray, and showing no transport. An FM-shaped fixture scrubbed back and played forward with its text following, keys playing it and audio out. The kit/core invariant table in wb-core's README in the shape of wb-run's ("kit/run's invariants here"): each kept invariant with its test, each changed or dropped one with why. The size is recorded in crates/wb-wasm/SIZE and the README. Retire what the Rust page no longer needs from the slice (the side panel's result, if a pane replaced it). The main thread dispatches the last review batch by surface before closing.

      Serves Lens Bench and the FM synth. Tier: Sonnet.
    criteria:
      - Lens Bench runs in the Rust page with editing, undo, diagnostics and the debugger, and a clocked fixture with the timeline, shown by screenshots and tests over wb-core (ZmcE7w's Vcc)
      - Each invariant in kit/core's README that still applies has a test, and each dropped one is listed with why, in wb-core's README (ZmcE7w's rkz)
```

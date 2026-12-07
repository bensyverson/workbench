# Design: the page core across two instances

*2026-12-07 (written 2026-12-06), session 61, leaf `pM6so3` (design61), under `ZmcE7w`. It settles the twelve questions of [the page core plan](2026-12-07-page-core-plan.md) ("Settled by the design leaf") and lists the wb-abi words leaf `abi` (`mPo7Dv`) adds. The behavioral references are the READMEs of kit/core, kit/page/host and kit/debugger: this ports decisions, not code. Nothing here is built. The only code is a measuring example, `crates/wb-run/examples/replay_cost.rs`.*

## Already decided (restated, not reopened)

- **Whole pipelines run in the wasm, and only flat values cross.** Trees never cross as objects (Ben, 2026-12-04, "One Rust core").
- **No workbench word in `web/`** (`crates/wb-bundle/tests/vocabulary.rs`).
- **Typing never waits for a run.** There are two instances of one wasm. The editor core holds texts, history, lex, parse and highlight, and runs no program. The run worker checks, runs and owns the live views ([web/README.md](../web/README.md), "Faults and sync").
- **The timeline holds the Program** ([design](2026-12-02-timeline-holds-the-program-design.md)). A clock-`none` workbench has no timeline, scrubber or checkpoints, and undo is its history (Ben, 2026-12-04).
- **Fork A is A1** (Ben, 2026-12-06): the chrome is Rust building wb-ui `DomNode` trees per pane, diffed by wb-ui's `Diff`. A3 is parked in the backlog.
- **Fork B is B1** (Ben, 2026-12-06): live text everywhere. The settle is the Apply. A text that does not build changes nothing. A history step is a typing group, and a timeline entry is each settled text that builds.
- **Size:** one wasm module. The first slice projects the total, and Ben hears about it past about 2.2 MB gzipped: a point to report, not a hard line (Ben, 2026-12-07).

## The shape in one paragraph

Each instance draws what it owns, into host nodes the editor core places. The editor core draws the dock, the Editor and Diagnostics panes, and the text half of the status line. The run worker draws the Run, Views and Debugger panes (later Workbench) and the run half of the status line. Every pane is a `wb_ui::view::View` over its own id range. A **pane host** is a fixed node that is never inside any diff: the dock moves it into a tile body with `MOVE`. What one instance tells the other goes as opaque bytes that the page forwards unread: a job, a report, a log tail, the run's diagnostics slots, the step in force, a source mark. The run worker's calls are all bounded. Long work runs in slices, and an edit never terminates the worker. A page-side watchdog is the one remaining termination, and recovery replays the log that the editor core keeps.

## The twelve questions

### 1. Which instance owns what, and draws which pane

**Settled: by state (the plan's a).**

| State | Owner | Pane or part it draws |
|---|---|---|
| texts, history, step ids, the parser's findings, the diagnostics list with its slots, the dock arrangement | editor core | the dock frame (tiles, strips, gutters, Views menu), **Editor** (its bar, the file picker, Undo and Redo, Download), **Diagnostics**, the status line's text half |
| the session: the run (a `Run` or a `WorkbenchRun`), its timeline, live views, Controls, key state, package tests, actions, the debugger's trace | run worker | **Run** (transport, scrubber, presets, Tests, Actions, the lock overlay), **Views**, **Debugger**, later **Workbench** (`4jWnye`), the status line's run half (T, "after N inputs", paused, underruns) |

Rules:

- **A pane host is a fixed node.** The editor core makes one per pane at `init`, with fixed ids below `1 << 20`, a constant in wb-core. Both instances are the same wasm, so the run worker knows the host ids from the same constant, with no ABI word. The status line has two fixed sub-hosts, one per half. The Editor pane's host holds the bar's host and the editor mount (`op::EDITOR`), as siblings.
- **Ids.** Editor-core pane *k* takes `[k << 20, (k + 1) << 20)` for *k* from 1 to 15, all below `VIEW_NODE_BASE`. Run-worker pane *k* takes `VIEW_NODE_BASE + k · VIEW_NODE_SPAN`. *k* = 0 is the live view and 1 is the views section (`live::CHROME_BASE`), as built. 2 is Run, 3 is Debugger, 4 is the status line's run half, and the rest are free. `boot.js` already routes an event by range. That routing stays as the one rule: an id from `VIEW_NODE_BASE` up is the run worker's.
- **A fresh run worker clears its hosts first.** Its first answer clears each host it draws (`CLEAR`). That way a replaced worker's nodes never collide with the new one's ids.
- **The run's findings reach the editor core's slots** as a `SLOTS` message: the run's notes, the halt and the tests. It is sent when they change, never every frame.
> **Corrected 2026-12-07 (Ben's ruling, delivery decisions): the pane set is not fixed.** Every view the app declares (each `ui` view, panel and the generated controls view) is its own dock pane in a run-worker id range; the Views pane and its chooser retire; the arrangement is saved per workbench, with the workbench file's placement as its default. The kit's own panes stay Editor, Diagnostics, Run and Debugger. The line below is the design as first settled.

- **The pane set is fixed** (Editor, Diagnostics, Run, Views, Debugger). An empty pane says why in its own body. Ask (`KaGZWY`) and Workbench (`4jWnye`) join by adding a pane id (the dock names no view).

**Passed over:** (b) the editor core draws everything from reports. That would push every run-state change, the time on every frame included, through the editor core with a schema of its own. It would be right only if the run worker could not reach the page except through the editor core. (c) One instance makes typing wait. It is ruled out.

### 2. One session across settles, and cancellation

**Settled: the plan's (a), with the recovery log defined and the slice made deterministic.**

- **One session in the run worker.** A settled text arrives as a job tagged with its history step. The job is checked, then taken in place (`rebuild_now`, or the composed run's in-place rebuild), or else judged whole as a new run, all or none (kit/core's commit point). Jobs are short. Checking `lens.bench` (16 KB) takes about 4 ms natively, process start included (measured below), and a rebuild is one `init`.
- **Every call is bounded.** Each hook call is held to bench-rt's budget (10,000,000 steps). A budget-exhausting loop measured 0.76 s on the tree walker and 1.67 s on the IR interpreter natively. The run worker findings measured 1.35 s for a 9,000,000-iteration IR loop in WebKit. **Long work runs in slices.** Playing forward after a scrub, a seek past the later history, package tests and recovery replay all run in slices. A slice is at most 64 instants, one rebuild or one test (the session leaf may tune the number). The slice is counted, not timed: the core has no clock, and a counted slice keeps tests exact. A call with work left answers a `MORE` request. `runner.js` then calls `live_continue()` in a later task inside the worker. Any job or event that arrived meanwhile therefore runs first, and the main thread is not involved.
- **No termination for an edit.** `CANCEL_RUN` goes away in the session leaf. It is a kind the core stops sending, so it is removed with no `VERSION` bump. `boot.js` keeps **one pending job slot, latest wins**: a job not yet posted is replaced by a newer one. This is kit/core's "of two loads the last asked wins", and a superseded settled text was never in force, so it is never on the timeline.
- **The watchdog.** `runner.js` times each call. A call with no answer after **10 s** terminates the worker and starts a fresh one. 10 s is about six times the slowest budget-exhausting hook measured natively. A legitimate call can still run a few hooks (one per part in a composed instant), so the margin is deliberate. The page then calls the editor core's `run_lost()`. The editor core answers with a **recovery job**: the texts and the log it holds. The fresh worker replays it in slices, and the status line says the run is being recovered. Recovery counts toward the restart cap that already exists (at most twice in 10 s, then stop).

  > Corrected 2026-12-07 (P8lnWi, review rev62e): that cap could never trip on watchdog losses, which are at least 10 s apart, so a deterministic hang recovered and hung every 10 s forever. Run losses now have their own cap: three in 60 s (`web/boot.js` `LOST_CAP`, `web/cap.js`), and every loss resets the page's frames, keys, lock and GPU state. Also: a job that arrives during a replay is answered after one slice and taken when the replay ends (`Taken::Deferred`); a recovered run plays the log's last text, says so (`WB005`) and claims no step.
- **The log the editor core keeps.** Each run-worker answer that logged inputs carries a `LOG` request holding a **log tail**: the index the log is cut to first (a rewind with `Drop` cuts it), then the new entries. The page forwards it to the editor core's `log_tail`. The call that hung never answered, so its input is not in the copy, and the replay stops short of the input that hung. The editor core keeps **the log, not the record**. Recovery checks no step hashes, and the hashes are almost all of a record (measured: 23,376,277 bytes of record against 62 bytes of log for 10 minutes of a block-rate synth). **A rebuild entry carries an edit against the text in force before it** (a range and its replacement), not the whole text. A Grip preview then costs tens of bytes where `lens.bench` would cost 16 KB, and wb-core's README notes about 27 KB per rebuild in the run's own record (job `AwBTjS`).
- **What recovery costs.** A replay costs about what the run spent stepping (table below): 10 minutes of a synth stepping 8 blocks a second replays in 44 to 163 ms natively, and the same at 375 blocks a second in 2.3 to 7.7 s. So recovery is fast for anything clocked like today's fixtures and seconds for an audio-rate run. Recovery is the path for a bug (a hang past the budgets, a panic), not an ordinary event, so a few seconds of "recovering" is acceptable. Typing does not wait on it.

**Passed over:** (b) terminating on every edit and replaying every time. A replay costs what the run cost, so an audio-rate session would stall seconds per edit. (c) A third worker for disposable checks: another 25 MB instance, and a check is already only milliseconds. Also passed over: **restoring from a state snapshot** the editor core keeps (a recent checkpoint's canonical bytes) instead of replaying from the start. It is parked in the backlog. It would be right if recovery replays measured in the page pass about 2 s for a workbench people use.

### 3. The timeline and the history, across instances

**Settled: the plan's (a).** Every history step has a `u32` id (leaf `texts`). A job carries the step it puts in force, the step it was made on (`base_step`) and the timeline's move count the editor core last heard. The run worker keeps a map from each logged rebuild to its step id. When the run moves to a moment with another text (scrub, seek, step, Resume), its answer carries `STEP { step, moves }`. The page forwards it to the editor core's `at_step`. The editor core moves its history there without making a step: the text, `canUndo` and `canRedo` become that moment's. It sends no job, because the run already holds that text.

- A job whose `base_step` or `moves` is not the run's current one is refused as **stale with cause timeline**. The editor core lists it as H012, naming what was dropped (kit/core's "A scrub drops the writes still waiting"). Then the `STEP` that follows moves the editor to the run's moment. Under B1, that means typing done during the scrub's race window is dropped and listed. The window is one round trip.
- An edit made at an earlier moment is a new step that drops the editor's later steps. The run drops its later history before taking it (`rewind(.., Drop)`, then `rebuild_now`), and only when the run would take it.
- A `STEP` naming a step the editor core no longer holds (another workbench was opened) is ignored, with nothing moved.
- A clock-`none` run sends no `STEP`. Its jobs still carry step ids, which are harmless.

**Passed over:** (b) the run worker holds the history (typing would wait), and (c) the editor core mirrors the timeline (two copies of one fact).

### 4. Where the timeline UI lives

**Settled as the plan says.** It lives in the Run pane (the run worker's): the transport row (Pause, Step, Resume), the scrubber as a native range input carrying the `slider` key mark (question 5), and T in the status line's run half. It is hidden when the run has no timeline (`Pacing::None`, or a composition with clock `none`). Then the status line says "after N inputs" (kit/page/host's "The clock source"). **Passed over:** putting the scrubber in the editor core's chrome. It would need the time on every frame to cross into the editor core, which question 1 rules out.

### 5. Key routing

**Settled: the plan's (a), as data both instances publish.**

- **Marks.** A node whose keys are its own carries the attribute `data-wb-keys`, set by an ordinary `ATTR` patch. The value `own` means every key pressed inside it is its own (the Ask box, a text field a view draws). `slider` means the slider keys pressed on it are its own (the scrubber). The attribute name and its two values are constants in wb-abi (`key_mark`), so `web/abi.js` carries them and `dom.js` names no meaning.
- **Tables.** Each instance publishes a `KEYS` request whenever its table changes. Each entry is a `KeyboardEvent.code`, an optional `key` letter, and a modifier mask, or `ANY`. The run worker's table is `wb_ui::keys::key_targets` over the session's Controls. The editor core's table holds its page-wide shortcuts: Undo and Redo outside the editor. Those entries match by letter first, then by physical key, as `text-input.js` finds Cmd+Z today. `dom.js` keeps the last table from each instance.
- **The rule in `dom.js`** (kit/page/host's `forRun` and `runsDefault` as data). A key-up always goes to the run worker, wherever the focus is. A key-down inside an `own` mark is not routed. A key-down in `INPUT`, `SELECT` or `TEXTAREA` other than `type=range` is not routed. A slider key on a `slider` mark is not routed. Any other key-down is matched against the editor core's table, then the run worker's. `preventDefault` is called exactly when a table matched. A matched key goes as an encoded `Event` of kind `KEY_DOWN` or `KEY_UP` (value: the code; node: the focused core node or 0) to the instance whose table matched. The editor core gets it through `chrome_event`, the run worker through `live_event`. A window `blur` sends `BLUR` to the run worker, which releases every held Control (`KeyState::release`) with the later history kept.
- **The lock.** The run worker draws the "Click to start" overlay when a Control takes keys or a device. The page's first gesture is the `GESTURE` event that exists today.

**Passed over:** (b) always forwarding and never preventing (arrow keys would scroll the page while they play), and (c) a third, synchronous instance on the main thread.

### 6. The chrome's model and its diff, under A1

**Settled.** Each pane is a pure function from its instance's state to a `DomNode` tree. It is shown through a `wb_ui::view::View` over the pane's host and id range, so it gets keyed children, a patch only for what changed, and the range reset that `View::show` already does when ids run out. The editor's text layer stays out of nodes (`Patch::Editor`: window and spans). `src/page.rs`'s fixed ids are retired, except for the pane hosts in question 1.

The decision A1 needs beyond the plan's text: **no host node is inside any diff.** A `View` reset clears its host, and a diff removes and remakes a node it cannot match (a tab that moved to another tile is a child of another parent). Either would destroy a subtree the other instance or the editor widget owns. So:

- The dock's diff draws the frame only: tiles, strips, tabs, gutters and empty tile bodies, each body keyed by its tile id.
- After the diff, the dock places each open pane's host into its body with `MOVE`, and a closed one into a hidden stash node. kit/page/host's `#dock-stash` did the same: a closed view is not destroyed. A host that is already in its body gets no patch. When a body is about to be removed, its host is moved to the stash first, in the same frame.
- `dom.js`'s `MOVE` uses `moveBefore` where the browser has it, so focus and a custom element's state survive (kit/page/host did this). Otherwise it appends.
- **Tab dragging needs no geometry word.** While a tab is dragged, the dock draws drop zones as nodes: each body's outer 22% strips and its middle, sized by CSS. A `POINTER_MOVE`'s `under` list (ABI version 7) names the zone or tab under the pointer, and the core decides from that. A gutter's drag reads the pointer's point against its split, which is a marked box (`MARK_BOX`, size by `RESIZE`). The narrow layout (900 px or less) reads the dock root's own `RESIZE`.
- The editor core takes encoded pointer and key events through a new `chrome_event` export. The three-number `event` call stays for the chrome's `CLICK` and `CHANGE`.

**Passed over:** one diff over the whole page with hosts inside. That is simpler, but a tab move would remake a pane's contents (the editor's textarea included) and lose the other instance's nodes. It would be right only if a single instance drew everything.

### 7. The frame loop

**Settled: the plan's (a).** The run worker asks for display frames with `FRAMES { on }`. It turns frames on when a clocked run is playing, a Grip drag is in flight or a view animates, and off otherwise. While frames are on, `requestAnimationFrame` on the main thread posts each frame's wall time to `live_frame(wall_ms)` (an `f64`; the `Event` floats are `f32` and too coarse for hours of milliseconds). **One frame is in flight.** A frame that fires while one is out replaces the waiting wall time (latest wins), and `wb_run::Driver` merges frames closer than 1/240 s. The answer carries the views' patches. **The drag's 16 ms `TIMER` and `livetick` retire** in favor of `FRAMES`: one mechanism, not two (smaller API surface). A clock-`none` run asks for frames only while a drag is in flight. Lens Bench at rest costs no frames.

**Passed over:** (b) `requestAnimationFrame` inside the worker, which not every browser has, and keeping the drag's timer beside the frame loop.

### 8. Persistence of the dock

**Settled.** At `init`, the editor core asks `STORAGE_GET { key }`. The key is a string the core chooses, and the page holds none. The page answers through `stored(tag, status, bytes)`, with status `FOUND`, `MISSING` or `REFUSED`. The dock draws the default until the answer comes. Each change of the arrangement asks `STORAGE_SET { key, bytes }`, which is not answered. The page guards the access, the read and the write. After one refusal it remembers that storage is refused for the visit and answers `REFUSED` without trying again. The arrangement is not logged and is not state of the thing built. It is one arrangement for the page, not one per workbench, as kit/page/host had it. *(Corrected 2026-12-07, Ben's ruling: one arrangement per workbench, since app views are panes; the storage key names the workbench.)* Unknown pane ids are dropped by `normalize`. **Passed over:** a per-workbench arrangement. It would be right if workbenches come to declare their own panes (the Workbench pane's layout is the workbench's own, `4jWnye`).

### 9. The debugger's crossing

**Settled as the plan says, with two calls of its own.** The trace stays in the run worker. It re-runs one call on the IR interpreter with a recording tracer and draws the Debugger pane. The current step's span crosses as `MARK { file, start, end, text_hash }` in UTF-16 units. The page forwards it to the editor core's `mark`, which paints the new span kind `MARK`. A stale hash is ignored, and an empty file name clears the mark.

- **The editor follows the mark to its file.** If the marked file is not the one shown, the editor core shows it and brings the line into the window. This is kit/core's `reveal` reduced to what a debugger needs. Passed over: keeping the shown file and painting the mark only when that file is next shown. That would be right if marks arrived without a person asking, which they do not.
- **A second `Interp` instantiation, not a run-time tracer** (question 12 has the size). The recording tracer is a separate monomorphization, so the session's IR runs pay nothing. Passed over: one instantiation with a run-time tracer, which costs a branch on every node of every IR run. It would be right if the module must shed about 19 KB more than any other cut would give. The pixel debugger (`4Czla0`) reuses the same recording tracer type, so there is no third copy.
- **A hook at the current instant** is re-run from the state before that instant. The debugger leaf takes it from the run's checkpoint before T: `rewind(T⁻, Keep)` and the run forward again change nothing observable, since the later history replays exactly. If that turns out awkward, a wb-run accessor for the state before the last instant is the alternative. The debugger leaf chooses and says why.

### 10. Downloads

**Settled as the plan says.** `DOWNLOAD` gains a tag (the new `f` word, below). The page saves it and reports the outcome to the instance that asked, through `saved(tag, outcome, code)`. The outcome is one of `SAVED` (the host's downloads), `DOWNLOADED` (a link) or `REFUSED`, with the platform's code as text. On `REFUSED` with `rejected_extension`, that instance answers with the file again as the one entry of a store-only zip named `<name>.zip` (`wb_package::zip_stored`). A refused `.zip` is not wrapped again. The instance writes the outcome line beside its own button. The core keeps no copy of the platform's allowlist. Both instances may download: the editor core for the page and for a package, the run worker for an action's file. `boot.js` routes each outcome by the instance whose frame carried the request. **Passed over:** zipping in `web/`, as kit/page/host did in JS. That would put a decision and a format in the thin layer, and it is right in no case the plan serves. Also passed over: an outcome matched to its download by order, with no tag. That would break as soon as two saves are in flight from two instances.

### 11. Package tests

**Settled as the plan says.** The Tests row in the Run pane is each manifest `examples` entry checked clean and each `refusals` entry refused with its code, pass or fail. The checks run in the run worker in slices (question 2). They are cancelled by an Open, and dropped by a job with a new package version. Results go to the editor core's `tests` slot through `SLOTS`. **Open** sends `OPEN { label, path }`, which the page forwards to the editor core's `open_file`: the example is opened alone as the Program, and opening starts a new history. Logged test expectations (kit/page's H006 to H008) wait for a Bench design and are parked in the backlog. **Passed over:** running the tests in the editor core, which would make it run checks during typing.

### 12. Size

Measured on the build at the head of this worktree (main at `6e7901b3`). Sizes are deterministic, so machine load does not apply. The command is `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `gzip -9 -c target/wasm32-unknown-unknown/release/wb_wasm.wasm | wc -c`.

| Build | gzipped bytes |
|---|---|
| unmodified | 1,986,716 (`crates/wb-wasm/SIZE` still says 1,930,213 and was not raised after the live views; within its 10%) |
| plus a probe export: check, `bench_ir::lower`, a call through `Interp<NoTrace>` | 2,017,429 (+30,713: the probe's own entry) |
| the same probe through `Interp::with_tracer` with a recording tracer (the appendix) | 2,036,251 (+18,822 over the probe on `NoTrace`; +49,535 over unmodified) |

So **the second instantiation itself costs about 19 KB gzipped**. The debugger needs the probe's call path too (check, lower, call), so expect about **+50 KB, plus its pane**. That sits at the low end of the plan's +20 to +120 KB.

**Projection** (the plan's per-leaf guesses, with the debugger replaced by the measured figure plus 5 to 15 KB of pane):

| | low | high |
|---|---|---|
| now | 1,986,716 | 1,986,716 |
| page core leaves: abi, texts, dock, panes, session, timeline, keys, packages (with the zip), actions, audio | +90 KB | +213 KB |
| composed, once linked | +30 KB | +80 KB |
| debugger | +55 KB | +65 KB |
| **page core total** | **≈ 2.16 MB** | **≈ 2.34 MB** |
| bench-gpu (its plan's guess, `4Czla0`) | +60 KB | +200 KB |
| **with the GPU tree** | **≈ 2.22 MB** | **≈ 2.54 MB** |

The page core alone straddles the 2.2 MB trigger, and with the GPU tree the low end passes it. **Recommendation:** no ruling is needed now (these are guesses), but expect the slice leaf's measured projection to send the size back to Ben, as ruled. The levers, cheapest first:

1. An editor-only build for the editor core's instance (a cargo feature that drops wb-run, bench-eval, the compiler and the render check). It halves nothing in the download, but gives back the second instance's memory and is the split Ben named.
2. Trimming the compiled engine, which came in at four times its estimate (`crates/wb-wasm/README.md`).
3. Loading bench-gpu as a second module only when a view has a surface (the GPU plan's question 1).

## Measurements

**Replay of a long FM-shaped log** (question 2). The command is `cargo run --release -p wb-run --example replay_cost [seconds]`, with the default of 600 s of play. It uses the FM-shaped parity fixtures (`crates/wb-run/tests/parity/mod.rs`), played live and then replayed from the record, on the tree walker (the page's live run today, `RunOptions::default()`) and the IR interpreter. It was run twice on 2026-12-06 natively on macOS (18 cores), at load averages of 10 to 12 and then 9 to 10. The wall times below are from both runs (ranges). Wasm was not measured.

| scenario (600 s) | steps | inputs | record bytes | log bytes | rebuild text bytes | replay ms, tree | replay ms, IR |
|---|---|---|---|---|---|---|---|
| synth, 8 blocks/s (the fixture's tick) | 4,801 | 0 | 482,786 | 62 | 0 | 150 to 163 | 44 to 62 |
| synth, 375 blocks/s (48 kHz in 128-sample blocks) | 225,001 | 0 | 23,376,277 | 62 | 0 | 7,352 to 7,713 | 2,318 to 2,969 |
| voices, a key down and up 4 times a second | 4,800 | 4,800 | 824,802 | 324,086 | 0 | 266 to 319 | 39 to 55 |
| synth with a text edit every 2 s (B1 rebuilds) | 4,801 | 299 | 743,723 | 240,967 | 215,544 | 224 to 399 | 206 to 533 |

The replay took 0.6 to 1.5 times the live play in every row, so a replay costs what the run cost. The log is small unless it holds whole texts, which is why rebuild entries are edits. A budget-exhausting hook took 0.76 s on the tree walker, 1.67 s on IR and 1.35 s on LIR (`wb bench run <file> spin --engine tree|ir|lir`, with `spin` a 100,000,000-iteration loop that traps on the 10,000,000-step budget; load about 6). A check of `lens.bench` took about 4 ms, process start included (20 runs of `wb bench check examples/lens-bench-live/lens.bench`).

**A second tracer instantiation** (question 12): see the table there. The probe is in the appendix. To reproduce, add it as `crates/wb-wasm/src/trace_probe.rs` with `mod trace_probe;`, a `pub(crate)` wrapper of `bytes`, and `bench-check`, `bench-ir` and `bench-rt` in wb-wasm's dependencies. Build, then revert. The `NoTrace` row uses `Interp::new` in the same probe.

## The wb-abi additions for leaf `abi`

One `VERSION` bump, from 8 to 9. `web/abi.js` is regenerated (`cargo run -p wb-abi --example gen_abi > web/abi.js`).

**Layout**

- **The request stride goes from 6 to 7 words**: a sixth argument `f` for every request. `DOWNLOAD` uses it as the tag its outcome names, and the GPU leaf's `GpuDraw` needs six arguments (program, node, width, height, uniforms' offset and length). Deciding it here lets both leaves use it.

**Request kinds** (numbers fixed now, so that the GPU leaf, which may land first or second, takes its own without renumbering)

| kind | from | args | the page |
|---|---|---|---|
| 1 to 7 | | as today; `DOWNLOAD` gains `f` = tag | `CANCEL_RUN` (5) is removed by the session leaf, with no bump |
| 8 `STORAGE_GET` | editor core | `a,b` key, `f` tag | reads, answers `stored(tag, status, bytes)` |
| 9 `STORAGE_SET` | editor core | `a,b` key, `c,d` bytes | writes; no answer |
| 10 `MARK` | run worker | `a,b` file name, `c` start, `d` end (UTF-16), `e` text hash | forwards to the editor core's `mark` |
| 11 `KEYS` | either | `a,b` an encoded `KeyTable` | keeps the table per instance (question 5) |
| 12 `FRAMES` | run worker | `a` 1 on, 0 off | starts or stops the frame loop (question 7) |
| 13 `STEP` | run worker | `a` step id, `b` move count | forwards to the editor core's `at_step` |
| 14 `LOG` | run worker | `a,b` an encoded `LogTail` | forwards to the editor core's `log_tail` |
| 15 `SLOTS` | run worker | `a,b` an encoded `RunSlots` (run, halted, tests) | forwards to the editor core's `run_slots` |
| 16 `MORE` | run worker | none | `runner.js` calls `live_continue()` in a later task |
| 17 `OPEN` | run worker | `a,b` package label, `c,d` path | forwards to the editor core's `open_file` |
| 18 to 20 | | reserved for the GPU leaf (`JGHsX5`): `GPU_PROGRAM`, `GPU_DRAW`, `GPU_READ` | |
| 21 and up | | reserved for the audio leaf | |

**Event kinds** (encoded `Event`): 14 `KEY_DOWN` and 15 `KEY_UP`, whose value is the `KeyboardEvent.code`, with node and mods as today. 16 `BLUR`, with no node.

**Groups and constants:** `span_kind::MARK = 9`; `store_status { FOUND, MISSING, REFUSED }`; `save_outcome { SAVED, DOWNLOADED, REFUSED }`; `key_mark { ATTR = "data-wb-keys", OWN = "own", SLIDER = "slider" }` (strings: the generator gains a string table); `key_mods::ANY`.

**Messages between the instances** (Rust only, in `run.rs` beside `RunJob`, under the same `VERSION`):

- `RunJob` gains `step` and `base_step` (`u32`), `moves`, `files` (the package files of the step: path and text) and `kind` (`TEXT`, `OPEN` or `RECOVER`). A recovery job carries the entry text, the files and the log.
- `RunReport` gains `step` and a refusal cause (`STALE_TIMELINE`).
- `LogTail { cut_to: u32, entries }`. An entry is a stamp, a kind, a name and the value as canonical JSON. A rebuild entry is an edit `{ start, del, insert }` against the text in force before it.
- `RunSlots { run, halted, tests }`, as lists of `RunDiag`.
- `KeyTable { entries: [{ code, key, mods }] }`.

**Exports** (wb-wasm; each a stub answering 0 until its leaf fills it):

- Editor core: `stored(tag, status, bytes, len)`, `saved(tag, outcome, code, len)`, `mark(file, len, start, end, hash)`, `at_step(step, moves)`, `log_tail(bytes, len)`, `run_slots(bytes, len)`, `open_file(label, len, path, len)`, `chrome_event(bytes, len)`, `run_lost()`.
- Run worker: `live_frame(wall_ms: f64)`, `live_continue()`, `saved(...)`. `KEY_DOWN`, `KEY_UP` and `BLUR` reach it through `live_event`.

**Thin layer (leaf `abi`):** `host.js` storage, guarded at the access, the read and the write, with a refusal remembered for the visit; and the download outcome. `dom.js` gets the key rule and the per-instance tables, `MOVE` by `moveBefore` where present, and encoded events from chrome nodes to `chrome_event`. `boot.js` forwards `MARK`, `STEP`, `LOG`, `SLOTS` and `OPEN` to the editor core and routes `saved` and `stored` by the instance that asked. `runner.js` gets the `MORE` loop inside the worker. **The frame loop and the watchdog are the session leaf's**: they decide behavior, not words. No storage key, pane name or other workbench word appears in `web/` (the vocabulary test bans `workbench`, so the key lives in the core).

**Sharing a `VERSION` bump with the GPU leaf (`JGHsX5`).** The two leaves cannot share one bump unless one of them builds both, which crosses their seams. They follow one another: **whichever lands first bumps to 9, and the second rebases and bumps to 10.** The numbers above are fixed now, and the stride is 7 for both, so the second lander only changes `VERSION` and regenerates `abi.js`. The audio leaf bumps again after both (11 or later). Note for the GPU leaf: the vocabulary test bans `shader`, and word splitting catches `gl.createShader` and `gl.shaderSource` in `web/gpu.js`. Its brief should say how to keep them out, or the list needs a ruling.

> **Correction (2026-12-07, abi62).** One agent built both leaves (`mPo7Dv` and the GPU leaf `JGHsX5`), so `VERSION` went from 8 to **9 once** for both and there is no 10 to rebase to; the audio leaf bumps from 9. The `shader` question was ruled: `crates/wb-bundle/tests/vocabulary.rs` allows an exact list of WebGL2 members (`createShader`, `shaderSource` ...) and nothing else with the word. What the leaf decided beyond the list above: the `KeyTable` match rule is the layout's letter first, then the physical key where the layout's letter is a non-Latin letter (a symbol or another Latin letter never falls back); `KEYS` tables are per instance, the editor core's asked first; `LogEntry.stamp` is a `u64` (two words), `kind` an unnamed `u32` for the session leaf to define; `RunJob.kind` is `job_kind { TEXT, OPEN, RECOVER }` and `RunReport.refusal` is `refusal { NONE, STALE_TIMELINE }`; `store_status` and `save_outcome` start at 1 so a stub's 0 never reads as an answer; `saved` is one export for both instances. The request layouts are in `crates/wb-abi/README.md`.


## Changes to the leaves below

Each is noted on its job. **None changes a leaf's scope enough to re-plan.**

| Leaf | Change |
|---|---|
| `abi` `mPo7Dv` | the concrete list above: stride 7, request kinds 8 to 17 with 18 to 20 and 21+ reserved, three event kinds, `chrome_event`, the `run.rs` messages; `runner.js` (the `MORE` loop) joins its seams |
| `texts` `V8AM34` | step ids are `u32`; the slots are host, tests, load, halted and run, with **no page slot** (the run worker's halts are `halted`); `run_slots` writes three of them; moving to a step by id is `timeline`'s |
| `dock` `skHKS8` | pane hosts are fixed and moved by `MOVE`, never inside a diff, with a stash for closed panes; drop zones are nodes read through `under`; pointer events through `chrome_event`; storage through `STORAGE_GET`/`SET` |
| `panes` `P3xT81` | the Editor pane is a diffed bar plus the fixed editor mount; the status line is two fixed sub-hosts, one per instance; each pane is a `View` over its id range |
| `session` `uE2G9V` | the recovery log (`LOG`, `log_tail`, a recovery job), counted slices with `MORE`, the 10 s watchdog in `runner.js`, latest-wins jobs in `boot.js`, `FRAMES` replacing the drag's `TIMER` and `livetick`, `CANCEL_RUN` removed, a fresh worker clearing its hosts |
| `timeline` `fecTEO` | `STEP` and `at_step`; the job's `base_step` and `moves`; a stale job is refused and listed as H012 |
| `keys` `CjLTpG` | the `data-wb-keys` marks, per-instance `KEYS` tables, `KEY_DOWN`/`KEY_UP`/`BLUR` events |
| `packages` `GUsoRN` | `DOWNLOAD`'s tag and `saved`; test results through `SLOTS`; `OPEN` for an example |
| `debugger` `KzxoGR` | the tracer size is measured (+18.8 KB for the second instantiation; take it); the editor follows the mark to its file; the leaf chooses how to get the state before T |
| `slice` `9zDPKX` | the projection above is the baseline its measured one replaces |
| `composed` `3lr1aW` | a note, no scope change (below) |

**Note for `composed` (comp61).** The session needs three things from a `WorkbenchRun`:
- After a rewind, which entry text is in force, as `Run::edited()` gives for one Program. The session maps it to a history step.
- `step()` usable as the unit of a slice.
- `replay_workbench` over a log that holds rebuilds, which a recovery replays.

The plan entry already implies the last two. The first may be new.

## Appendix: the tracer probe

```rust
// crates/wb-wasm/src/trace_probe.rs (measured, then removed)
use bench_ir::interp::{Event, Interp, Tracer};
use bench_rt::{Budget, Engine, Val};

struct Rec(Vec<(u32, u32, u32, Vec<Val>)>);

impl Tracer for Rec {
    fn node(&mut self, e: &Event<'_>) {
        if self.0.len() < 10_000 {
            self.0.push((e.func.index() as u32, e.span.range.start as u32, e.span.range.end as u32,
                         e.touched.iter().map(|(_, v)| v.clone()).collect()));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trace_probe(ptr: *const u8, len: usize) -> u32 {
    let text = std::str::from_utf8(crate::bytes_pub(ptr, len)).unwrap_or("");
    let c = bench_check::check("a.bench", text, &bench_check::MemorySources::new());
    let Ok(prog) = bench_ir::lower(&c, &["f"]) else { return 0 };
    let Ok(it) = Interp::with_tracer(&prog, Rec(Vec::new())) else { return 0 };
    let mut it = it.with_checked(&c);
    let _ = it.execute("f", Vec::new(), Budget::default());
    it.into_tracer().0.iter().map(|s| s.3.len() as u32 + s.1).sum()
}
```

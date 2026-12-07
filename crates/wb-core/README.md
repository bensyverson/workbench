# wb-core: the page's model

What the page is, decided in Rust: the open document (UTF-8 text with a UTF-16 map at the edge, undo history, highlight spans, diagnostics), the chrome (a bar with a function picker, the editor, a side panel with the result and the findings) and the result views, all answered as [`wb_abi::Frame`](../wb-abi/README.md)s of DOM patches. [wb-wasm](../wb-wasm/README.md) exports a `Session` and nothing else; the page's `web/` layer draws what comes back. Builds for `wasm32-unknown-unknown`.

```rust,ignore
let mut s = wb_core::Session::new();
let chrome = s.init();                                   // patches for the page's first paint
let units: Vec<u16> = "bench 1\nfn one() -> int { return 1 }\n".encode_utf16().collect();
let opened = s.load("a.bench", &units, 0.0);             // text, spans, the picker; a timer request
let settled = s.tick(300.0);                             // checks, runs `one`, patches the result
```

## API

| Item | Does |
|---|---|
| `Session::init()`, `load(name, text, now)` | the chrome; open a document (replaces the text and clears the undo history) |
| `edit(start, end, text, now)`, `replace_text(text, caret, now)` | an edit in UTF-16 units (`Err(Refused::Range)` off a character boundary); the whole box's text, for what an edit cannot say: the core finds the one range it differs by |
| `undo(now)`, `redo(now)`, `compose(on, now)` | history is the core's; an IME composition is one step |
| `set_window(lo, hi)` | the lines a frame carries text and spans for (the page's visible window and a margin) |
| `tick(now)` | the core-decided debounce: a deferred reparse (documents of 200 KB or more) and the settled check-and-run, 250 ms after the last edit |
| `event(node, kind, value, now)` | a click or change on a node the chrome listens on (the picker, the download button) |
| `bundle(wasm)` | a download request of the single-file page, built by [wb-bundle](../wb-bundle/README.md) |
| `panic_notice(message)`, `stopped_notice(message)` | the restarted core shows why; or, when the page has stopped restarting a core that keeps failing, says so and that the text is kept read-only |
| `model::Model`, `history::History` | the text model and its undo grouping (a typing run, a backspace run, one composition each; a pause, a newline or a paste closes a group) |
| `result::{render, classify, Outcome}` | a value by its shape: text, a table for a list of records, a plot (one SVG path of dots) for a list of number pairs |
| `Session::with_remote_runs()`, `apply_report(bytes)`, `run_failed(job, message)`, `run::run_job(job, compiler)` | the split: a remote session never runs a program. At a settle it asks the host for a run (`Request::Run`, an encoded [`wb_abi::RunJob`](../wb-abi/README.md)); the run worker's `run_job` checks and runs it and answers a `RunReport`; `apply_report` paints it, or drops it (`Ok(None)`) when an edit or a picker choice came since (`running` no longer names its job). An edit with a run out also asks `Request::CancelRun`. The page's wasm is remote; a native `Session::new()` runs at the settle itself |
| `Session::commit(start, del, text, base_hash, now)` | a Grip's release from the live views: the one edit as an undo step of its own (typing before and after never merges into it), refused (`None`) when the text is no longer the one with `base_hash` or the range is off a character boundary; the frame carries the step for the editor to apply, as an undo does |
| `live::{Live, ViewInfo, Reply, Commit}` | the live views of a settled file (leaf `p8UBsO`), opened on the run worker's instance: `Live::open(name, text)` is `Ok(None)` for a file with no Program whose language declares views; `views()`, `findings()` (the render check's, joined to the report), `show(index)` (the views section: a chooser and the chosen view's host, patches with ids from `CHROME_BASE` and `VIEW_NODE_BASE` up), `choose`, `event(Event)` (a view's pointer events by pointer id: a Grip's press, move, release and cancel; a cancel for a node the view no longer knows still cancels), `tick()` (one preview a frame while a drag is in flight, `Reply::wake`). A preview is a rebuild of the run (wb-run `rebuild_now`) so it is in the log; a release is a `Commit` (one UTF-16 edit and the hash of the text it was described against). The run borrows the texts it checked, so a `Live` owns them in one allocation it frees on drop (the crate's one `unsafe`, in `live.rs`); `live_host.rs` is the Grip host lifted from `wb-ui`'s `tests/it/grips/rig.rs`, `live_render.rs` the call of a `ui` entry. `live::CODES` is the page's own code table (`WB001`, a warning at 0..0, when a file's views could not open). A panel is a chooser entry too (`ViewInfo::kind`): its host is a `wb-panel` box the page marks and reports the size of (`RESIZE`, then `resize`), the widths it needs go out as one `take_request()` a frame (`Request::Measure`) and `measured(answer)` draws it, solving again only for the answer to the ask in flight (`Panel::settle` counts every round that still misses). A click on a tab is the page's own; a click, a slider or a pick that sends is routed by wb-ui's `route` to the Controls' `Player`, whose recorded decisions `live/controls.rs` applies: a record is logged as an input and the run stepped, a preview is a rebuild with the literal written (once a frame), a commit is a `Commit`. `devices()` names what the page should listen to (`Request::Devices`); a `GAMEPAD` or `MIDI` event (JSON in `value`) is read by wb-ui's adapters and played, once a `GESTURE` has come when any Control declares a device. Not yet: the generated controls view as a chooser entry, key routing; the live run keeps every checked text until the `Live` drops (job `AwBTjS`) |
| `Session::with_compiler(compiler)`, `run::run_function(name, text, function, compiler)` | `wb bench run` through [wb-commands](../wb-commands/README.md), as an `Outcome`: with `--engine wasm` when the session hosts a compiler (wb-wasm gives it one in the page; natively there is none and the tree walker runs), so the page runs compiled code and a program the compiler refuses falls back to the IR interpreter |

## Invariants

- **No workbench vocabulary.** The result views are chosen by a value's shape, never by what it means; the picker lists the file's functions that take no parameters.
- **The text is decided here, once.** The page never diffs or stores the document: it reports ranges, or hands the whole box over and the core diffs.
- **Replacing the document clears the undo history**, so an old step never edits new text.
- **A composition is one step in WebKit's commit order too.** WebKit confirms a composition by deleting the pending text, inserting the final text, then firing `compositionend`; the delete empties the composition's group (it is dropped) and the insert, still composing, becomes the step (`model::tests::a_webkit_commit_is_one_undo_step`).
- **Every frame carries a hash of the whole text** (`wb_abi::text_hash` over the UTF-16 units the core holds), so the page's idle check compares content. An unpaired surrogate in what the page hands over is U+FFFD here, and the page replaces it in the box too.
- **Frames carry the window only**: line starts, text and spans for the lines asked for, so a key's frame is a few KB on a 10,000-line file.
- **A frame patches only what changed** (status, picker options, findings rows, result), compared against what the page shows.
- **A Grip drag keeps a bounded set of checked texts** *(issue `AwBTjS`)*. The live views' cache (`live_host.rs`) holds the Programs of the last two texts shown (a drag's base, which each frame writes against, and its preview, which each frame renders), each on a `CheckedRef` it shares with the run's build of the same text (`Run::checked_of`) when the run holds one; the run keeps only the builds a checkpoint can bring back (wb-run's README, Rebuilds). A preview frame checks its text once, and what no holder needs is freed: 300 frames of a drag on `lens.bench` grew the process ~8 MB, the run's record (it was ~1 GB; `cargo test -p wb-core --test live_memory -- --nocapture`). Passed over: one cache slot (each frame then checked the base again), and a `Store` that frees (wb-run's README).
- **Per edit the whole file is lexed and parsed once** (`bench_syntax::parse` returns its tokens); the check and the run wait for `SETTLE_MS` of quiet.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p wb-core --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. `tests/live_memory.rs` is its own binary because it reads the process's resident size, which the `it` binary's parallel tests would move. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

## Traps

- **Findings from the checker vanish on the next keystroke** → by design: they describe the text they were computed for; the parser's findings show immediately and the checker's return when the page settles. (confirmed 2026-12-04)

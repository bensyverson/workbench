# wb-wasm: the core's exports

The one wasm the page loads. It exports raw functions (no bindgen, no crates) over [wb-core](../wb-core/README.md)'s `Session`: each call takes flat values (numbers, and UTF-16 or byte buffers the page wrote with `alloc`) and answers with the length of one encoded [frame](../wb-abi/README.md) at `frame_ptr()`, or a negative code. It holds no decision; anything beyond an export is a bug here. Built with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`; the file is `target/wasm32-unknown-unknown/release/wb_wasm.wasm`. Bundle it with `wb bundle` ([wb-commands](../wb-commands/README.md)).

## Exports

| Export | Does | Answer |
|---|---|---|
| `frame_version()` | the frame layout version this build writes (`wb_abi::schema::VERSION`); `web/test/wasm.mjs` compares it with `abi.js` | version |
| `alloc(bytes)`, `dealloc(ptr, bytes)`, `frame_ptr()` | memory for the page to write into; where the last answer is | pointer |
| `init()` | the chrome's frame; installs the panic hook | frame length |
| `load(name, nameUnits, text, textUnits, now)` | opens a document (clears the undo history) | frame |
| `edit(start, end, text, units, now)` | an edit in UTF-16 units | frame, or -1 (not on character boundaries) |
| `replace_text(text, units, caret, now)` | the box's whole text; the core finds the one range that changed | frame |
| `undo(now)`, `redo(now)` | history | frame, or -2 (nothing to do) |
| `compose(on, now)`, `set_window(lo, hi)`, `tick(now)`, `event(node, kind, value, now)` | an IME composition; the visible lines; time; a click or change by node id | frame (`tick`: 0 when nothing was due) |
| `bundle(wasm, bytes)` | the page hands over its own bytes; the frame asks it to download the single-file page | frame |
| `panic_notice(msg, bytes)`, `stopped_notice(msg, bytes)`, `panic_ptr()`, `panic_len()` | a panic message out of a dead instance, and into the new one; or the notice that the page stopped restarting a core that keeps failing | frame / pointer / length |
| `run_job(job, bytes)` | the run worker's call: checks and runs an encoded `RunJob`, answers an encoded `RunReport` at `frame_ptr()` (not a frame; the page forwards it unread), or -3. The editor core never calls it, the run worker never calls anything else | report length / -3 |
| `apply_report(report, bytes)`, `run_failed(job, msg, bytes)` | the editor core's side: paint the report (a frame), or 0 when it is stale; a stop for a run worker that died, or for bytes that are not a report while a run is out (-3 when none is) | frame / 0 / -3 |
| `live_show(index)`, `live_choose(node, kind, value)`, `live_event(event, bytes)`, `live_tick()` | the run worker's live views (the instance that ran the job: `run_job` opens them and adds the render check's findings to the report). Each answers a frame with the view's patches (a `Timer` request while a drag is in flight, and for a Grip's release `edit` and `text_hash`: the one edit and the hash of the text it is described against), 0 when the job had no views | frame / 0 |
| `commit(start, del, text, units, hash, now)` | the editor core's side of that release: one undo step, refused with -2 when the text is not the one with `hash` | frame / -2 |
| `text_units()` | the document's UTF-16 text at `frame_ptr()`, for the page's sync check | unit count |
| `crash_for_test()` | panics on purpose, for the boundary test | traps |

## Invariants

- **A panic is a bug, and the page survives it**: the hook stores the message; the call traps; the page reads `panic_ptr()`, starts a fresh instance, reloads the text it kept and passes the message to `panic_notice`.
- **Every `unsafe` is a pointer the page wrote** (`units`, `bytes`, `alloc`, `dealloc`), each with a `SAFETY` comment.
- **Compiled code** (`src/compiled.rs`, wasm only): the core links with `--export-table --growable-table` (`.cargo/config.toml`) and calls a compiled module's entry through its own table slot, with no JavaScript on the path. It exports `rt_chunk(min)`, `rt_prim(prim, site, args, result)` (the primitive bridge, bench-wasm's `bridge_call` over this core's memory and table) and `bench_math_<name>` for the module to import, and imports `env.instantiate(bytes, len, block) -> first slot or a negative code`, `env.release(first, n)` and `env.call(slot, args, result) -> status or -1` (the entry call, wrapped so an exception from compiled code, such as the engine's stack running out, is a status and never unwinds through the core's held borrows) from the thin layer (`web/compiled.js`). The run worker's `run_job` hosts a `WasmBackend` compiler (wasm builds only; the page's `Session` is remote and has none), so the settled run of the chosen function is `--engine wasm` and every host of this wasm, the editor core's included, must provide the three imports (`web/test/wasm.mjs` `instantiateCore` does for the tests); a program the compiler refuses runs on the IR interpreter. A resident session's chunks (`Backend::region_open`, `region_select`, `region_free`: bench-wasm's README, "Resident sessions") are a third list, `KEEP`, each chunk tagged with its region: `run_free` clears the run's list and leaves them, and `region_free` drops one region's. `rt_chunk` and `run_chunk` serve the selected region (0, the run's own, by default). Memory the module reads and writes is chunks the core owns (`Chunk`), found again by address, so every access is bounds-checked in safe code; the unsafe is the table calls (`at`) and the three imports, each with a SAFETY comment.
- **The size budget**: the gzipped wasm is checked against [`SIZE`](SIZE) (more than 10% over fails `tests/it/size.rs` when a built wasm is present). 2026-12-06 (compiled engine, `--engine lir|wasm` in wb-commands): 499,429 to 1,126,041 bytes gzipped (+626,612, +125%; `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `gzip -9 -c`), because the core now links the whole lowering, the LIR and its interpreter and the encoder: about four times the design's estimate of 100 to 150 KB. `SIZE` was raised to it; trimming is a separate decision. 2026-12-06 (the page's Session hosts the compiler): 1,126,041 to 1,137,224 (+11,183, +1.0%); `SIZE` raised to it. 2026-12-06 (the run worker, a second instance of this same wasm): 1,137,224 to 1,142,526 (+5,302, +0.5%); `SIZE` raised to it. 2026-12-06 (the primitive bridge, `rt_prim`): 1,142,526 to 1,224,180 (+81,654, +7.1%), mostly a third monomorphization of bench-rt's primitives (`CoreHost`'s provided methods, for the bridge's host beside bench-eval's and the IR interpreter's); `SIZE` raised to it. 2026-12-06 (the live views: wb-ui, wb-run's `Run`, bench-eval's Program and the render check now link into the core): 1,224,180 to 1,876,884 (+652,704, +53.3%; `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `gzip -9 -c`); `SIZE` raised to it, trimming is a separate decision (the editor core's instance carries code only the run worker's needs). Each instance also asks for 25 MB of initial memory (node, `web/test/wasm.mjs`), so the page now holds two.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p wb-wasm --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

`cargo test -p wb-wasm` calls the exports natively with real pointers (the same functions the wasm exports). `web/test/` loads the wasm-dev build in node (failing, not skipping, when it is missing or stale) and drives the page's own decoder over it.

## Traps

- **`cargo test` shows 0 tests in `tests/it/size.rs`** → the release wasm is not built; build it first (see above), the test skips quietly without it. (confirmed 2026-12-04)

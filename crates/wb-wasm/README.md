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
| `text_units()` | the document's UTF-16 text at `frame_ptr()`, for the page's sync check | unit count |
| `crash_for_test()` | panics on purpose, for the boundary test | traps |

## Invariants

- **A panic is a bug, and the page survives it**: the hook stores the message; the call traps; the page reads `panic_ptr()`, starts a fresh instance, reloads the text it kept and passes the message to `panic_notice`.
- **Every `unsafe` is a pointer the page wrote** (`units`, `bytes`, `alloc`, `dealloc`), each with a `SAFETY` comment.
- **The size budget**: the gzipped wasm is checked against [`SIZE`](SIZE) (more than 10% over fails `tests/size.rs` when a built wasm is present).

## Tests

`cargo test -p wb-wasm` calls the exports natively with real pointers (the same functions the wasm exports). `web/test/` loads the built wasm in node and drives the page's own decoder over it.

## Traps

- **`cargo test` shows 0 tests in `tests/size.rs`** → the release wasm is not built; build it first (see above), the test skips quietly without it. (confirmed 2026-12-04)

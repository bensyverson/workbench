# web: the thin layer

The browser side of the page: it draws what the core sends and forwards what the user does. Every branch here is about the browser, never about what a program is for; `crates/wb-bundle/tests/vocabulary.rs` greps this folder for workbench words and refuses them. The chrome (bar, picker, findings, result) is DOM patches the Rust core computes; only `host.css` is static.

| File | Does |
|---|---|
| `abi.js` | the frame's constants and `readFrame` (**generated** by `cargo run -p wb-abi --example gen_abi > web/abi.js`; do not edit) |
| `dom.js` | applies patches by node id and forwards events from the nodes the core listens on |
| `text-input.js` | the editor: a `<textarea>` over a highlight layer; turns events into edits, paints the window the core sends; refuses input while an undo or redo is in flight; its idle check compares a hash of the box with the core's; `normalizeText` (LF line ends, no unpaired surrogate) |
| `host.js` | the core in a blob-URL Worker fed the wasm bytes (inline on the main thread if no Worker), the per-call trace, downloads (the host's `downloads.save` when `window.claude` resolves it, else a link) |
| `boot.js` | finds the wasm and documents the page carries, wires the rest, restarts the core after a fault (a panic, a depth trap, a frame it cannot read) with the text kept, at most twice in 10 s; then it shows the notice and leaves the text in a read-only box |
| `index.html`, `host.css` | the page skeleton with three markers, and its stylesheet |

`wb bundle` ([wb-commands](../crates/wb-commands/README.md)) joins these into one file: the modules concatenate in the order `crates/wb-bundle/src/lib.rs` lists, so imports are one line each at column 0, `export` is only a line's first word, and no two modules declare the same top-level name. Open the page with `?trace` for a per-key readout (event to post, post to worker, wasm, worker to page, apply). Tests: `node --test web/test/` (the boundary test needs the release wasm; see `crates/wb-wasm/README.md`).

## Faults and sync

- **The box and the core hold one text.** The page opens a document as `normalizeText` leaves it (CR and CRLF become LF, an unpaired surrogate U+FFFD) and does the same to whatever it hands the core whole. While an undo or redo is in flight `beforeinput` is cancelled, since an edit then would be described against text the step is about to change. Idle for 400 ms, the box's length and then `hashUnits` of its text are compared with the last frame's `textHash`; any difference is healed by handing the box's text to the core.
- **A fault restarts the core, under a cap.** A trap that is not a stack overflow, and a frame `readFrame` refuses, take the same road as a panic: `recover` keeps the text and starts a fresh core. A third failure within 10 s stops it: the notice (`stopped_notice`) shows and the box goes read-only. A `RangeError` is a depth trap only when its message names the call stack.
- **Downloads.** `probeDownloads` asks `window.claude.use("downloads")` without waiting (it never resolves within the first run). When it resolves, `download` calls `save({ filename, data })` for the request a click caused; a rejection (a declined save) is shown as a short message over the page. Before that, and anywhere without `window.claude` (file://), the plain `<a download>`.
- **Diagnostics are in place.** `highlightHtml` underlines each diagnostic's range in the highlight layer (`.err`, a wavy line) with its message as the `title` (hover); the side list repeats them with line and column.

## Traps


- **A key feels slow on a very large file and the wasm call is small** → open `?trace`: the legs name where the time goes; the browser's own text layout of a 400 KB `<textarea>` is outside every leg and unmeasured headless. (confirmed 2026-12-04)
- **`node --test web/test/` reports 0 tests run for the boundary file** → build the release wasm first. (confirmed 2026-12-04)
- **The caret or selection sits off the painted text, worse further down** → measure in WebKit, not node: `sleepy eval file://…/target/page-slice/demo.html --file <script>` on the layers' computed fonts and line tops; a UA default font on any element in `.wb-hl` breaks the 20px pitch. (confirmed 2026-12-04)
- **A boot test times out "waiting for the notice" or "the picker"** → the release wasm in `target/` predates an ABI change (frame VERSION): rebuild it with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`; the hook does not. (confirmed 2026-12-04)

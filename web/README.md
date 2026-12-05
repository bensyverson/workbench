# web: the thin layer

The browser side of the page: it draws what the core sends and forwards what the user does. Every branch here is about the browser, never about what a program is for; `crates/wb-bundle/tests/vocabulary.rs` greps this folder for workbench words and refuses them. The chrome (bar, picker, findings, result) is DOM patches the Rust core computes; only `host.css` is static.

| File | Does |
|---|---|
| `abi.js` | the frame's constants and `readFrame` (**generated** by `cargo run -p wb-abi --example gen_abi > web/abi.js`; do not edit) |
| `dom.js` | applies patches by node id and forwards events from the nodes the core listens on |
| `text-input.js` | the editor: a `<textarea>` over a highlight layer; turns events into edits, paints the window the core sends |
| `host.js` | the core in a blob-URL Worker fed the wasm bytes (inline on the main thread if no Worker), the per-call trace, downloads |
| `boot.js` | finds the wasm and documents the page carries, wires the rest, restarts the core after a panic with the text kept |
| `index.html`, `host.css` | the page skeleton with three markers, and its stylesheet |

`wb bundle` ([wb-commands](../crates/wb-commands/README.md)) joins these into one file: the modules concatenate in the order `crates/wb-bundle/src/lib.rs` lists, so imports are one line each at column 0, `export` is only a line's first word, and no two modules declare the same top-level name. Open the page with `?trace` for a per-key readout (event to post, post to worker, wasm, worker to page, apply). Tests: `node --test web/test/` (the boundary test needs the release wasm; see `crates/wb-wasm/README.md`).

## Traps

- **A key feels slow on a very large file and the wasm call is small** → open `?trace`: the legs name where the time goes; the browser's own text layout of a 400 KB `<textarea>` is outside every leg and unmeasured headless. (confirmed 2026-12-04)
- **`node --test web/test/` reports 0 tests run for the boundary file** → build the release wasm first. (confirmed 2026-12-04)
- **The caret or selection sits off the painted text, worse further down** → measure in WebKit, not node: `sleepy eval file://…/target/page-slice/demo.html --file <script>` on the layers' computed fonts and line tops; a UA default font on any element in `.wb-hl` breaks the 20px pitch. (confirmed 2026-12-04)

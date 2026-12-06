# page-slice: headless measurements of the first page slice

`measure.mjs` loads the built wasm in node and prints: the wasm's size, cold start, the size and decode and apply cost of each kind of frame, and the per-key trip through a worker thread for the editor spike's core (before) and the product's (after) on a 347-line and a 10,000-line file. `key-worker.mjs` is the worker thread it starts. The findings are in [the slice's findings note](../../project/2026-12-04-page-slice-findings.md).

```
cargo build --release --target wasm32-unknown-unknown -p wb-wasm
cargo build --release --target wasm32-unknown-unknown --manifest-path spike/editor/core/Cargo.toml
node scripts/page-slice/measure.mjs
```

The first command alone is enough for everything but the "before" rows (the spike's own build is outside the workspace). Timings are medians of 200 runs on the machine that runs them; there is no browser, so no layout, paint, IME or `<textarea>` cost is in any figure.

## Typing while a run is in flight (headless WebKit)

`run-doc.mjs` writes the 10,000-line document; `typing-during-run.body.txt` types into the bundled page while a settled run is out and `cold-start.body.txt` reads when the first frames painted. Both are async function bodies for `sleepy eval --file` (not modules, so `tsc` skips them; the page needs `?trace`). The method and the numbers are in [the run worker findings](../../project/2026-12-06-run-worker-findings.md); the commands are there too.

## Records

- Frame sizes are bytes of the encoded frame as the page receives it.
- "decode" is `web/abi.js`'s `readFrame`; "apply" is `web/dom.js`'s patch walk over a fake DOM (a floor: a real DOM costs more).
- Per-key legs: main thread before posting, post to worker, wasm call (edit, reparse, window frame), worker to main, decode. They are the legs `web/host.js`'s `?trace` readout shows in the browser.

## Traps

- **The "before" rows fail to load a wasm** → build the spike's core first (second command above); it is not part of the workspace. (confirmed 2026-12-04)
- **The "before" and "after" frame sizes differ by 4x** → by design: the product's frame carries the visible window's text (about 8 KB) so the page never reads the textarea's whole value; the spike's frame carried spans only. (confirmed 2026-12-04)

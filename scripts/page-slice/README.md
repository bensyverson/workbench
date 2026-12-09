# page-slice: browser measurements of the first page slice

> **`measure.mjs` and `key-worker.mjs` deleted 2026-12-09.** The headless node measurements read the editor spike (`spike/`, deleted with the JS kit) for their "before" rows, and had also gone stale against the core's call protocol (the `load`, `tick`, `window` and `edit` ops they drive no longer exist, so the product half failed with "unknown op"). The last commit holding them, and the spike baseline, is `f17fc1ef`; their figures are in [the slice's findings note](../../project/2026-12-04-page-slice-findings.md). A new node measurement would be written against `web/host.js`'s current ops, not revived.

## Typing while a run is in flight (headless WebKit)

`run-doc.mjs` writes the 10,000-line document; `typing-during-run.body.txt` types into the bundled page while a settled run is out and `cold-start.body.txt` reads when the first frames painted. Both are async function bodies for `sleepy eval --file` (not modules, so `tsc` skips them; the page needs `?trace`). The method and the numbers are in [the run worker findings](../../project/2026-12-06-run-worker-findings.md); the commands are there too.

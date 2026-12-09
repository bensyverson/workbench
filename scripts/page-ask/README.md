# page-ask: the Ask view in the bundled page, with a stand-in `window.claude`

Runs the in-page agent ([wb-agent](../../crates/wb-agent/README.md)) in a bundled page on a machine with no Claude host: `fake-claude.js` is a stand-in for an artifact's `window.claude` whose `use("sample")` resolves to a scripted `sample` that calls the page's one tool the way a model would, and `make-local.mjs` puts it in front of a bundled page. Never published. The JS-era stand-in for the old page is `scripts/slice-artifact/fake-claude.js` (deleted 2026-12-09; last commit holding it `f17fc1ef`).

```sh
cargo build --target wasm32-unknown-unknown --profile wasm-dev -p wb-wasm
cargo run -p wb-cli -- bundle <file.bench> --wasm target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm --out target/page-ask/page.html
node scripts/page-ask/make-local.mjs target/page-ask/page.html target/page-ask/local-fake.html
sleepy shot "file://$PWD/target/page-ask/local-fake.html" --size 1280x900 --click ".wb-tab:nth-of-type(3)" --fill ".wb-ask textarea=make the gain 2" --focus ".wb-ask textarea" --press Enter --wait-for "js:[...document.querySelectorAll('.wb-ask-bar button')].some(b => b.textContent === 'Undo this request')" --out shot.png
```

`<file.bench>` is any Bench file; a workbench file takes its packages with `--package <folder>` as `wb bundle` says. The scripted request reads the file and changes one value with one `edit` (a lens's f-number in the camera workbench, or a `gain` constant), then checks or runs. The request's words choose another script: `wait` (goes on until Stop), `break` (applies a text that does not build, which changes nothing), `limit` (a usage-limit error), `gone` (`not_granted`, which hides the feature). The page's query: `use=null` (no sample), `tools=no` (`limits()` without tools), `delay=<ms>` between steps.

To see what a real host sends `sample`, open the Events panel (the button, or Ctrl+Alt+E): each request logs `sample <id> start`, one line per `onText` with the text length and the change in length (`delta`; a payload that is not `{ text }` is named), and `end` or `failed`, each with a timestamp, and `wbEvents()` returns them.

Evidence: [the Ask pane as a chat](../../project/2026-12-07-ask-chat.png): a request sent with Return and run to its end, the transcript above and scrolled to its end, the box and its bar under it. ([The first screenshot](../../project/2026-12-07-ask-view-request.png) shows the view as a section of the Run pane, before it had a pane.)

## Traps

- **The Ask view is not on screen** → it is the "Ask" tab of the dock, beside Run, and shows only when `sample` resolved with tools; a shot must open the tab first (`--click ".wb-tab:nth-of-type(3)"`). (confirmed 2026-12-07)
- **`sleepy shot` takes the box's words as `<selector>=<value>`** → one `--fill` argument, not two. (confirmed 2026-12-07)

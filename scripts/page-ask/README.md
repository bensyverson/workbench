# page-ask: the Ask view in the bundled page, with a stand-in `window.claude`

Runs the in-page agent ([wb-agent](../../crates/wb-agent/README.md)) in a bundled page on a machine with no Claude host: `fake-claude.js` is a stand-in for an artifact's `window.claude` whose `use("sample")` resolves to a scripted `sample` that calls the page's one tool the way a model would, and `make-local.mjs` puts it in front of a bundled page. Never published. The JS-era stand-in for the old page is [scripts/slice-artifact/fake-claude.js](../slice-artifact/fake-claude.js).

```sh
cargo build --target wasm32-unknown-unknown --profile wasm-dev -p wb-wasm
cargo run -p wb-cli -- bundle <file.bench> --wasm target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm --out target/page-ask/page.html
node scripts/page-ask/make-local.mjs target/page-ask/page.html target/page-ask/local-fake.html
sleepy shot "file://$PWD/target/page-ask/local-fake.html" --size 1280x900 --fill ".wb-ask textarea=make the gain 2" --click ".wb-ask-bar button" --wait-for "js:[...document.querySelectorAll('.wb-ask-bar button')].some(b => b.textContent === 'Undo this request')" --out shot.png
```

`<file.bench>` is any Bench file; a workbench file takes its packages with `--package <folder>` as `wb bundle` says. The scripted request reads the file and changes one value with one `edit` (a lens's f-number in the camera workbench, or a `gain` constant), then checks or runs. The request's words choose another script: `wait` (goes on until Stop), `break` (applies a text that does not build, which changes nothing), `limit` (a usage-limit error), `gone` (`not_granted`, which hides the feature). The page's query: `use=null` (no sample), `tools=no` (`limits()` without tools), `delay=<ms>` between steps.

Evidence: [the first screenshot](../../project/2026-12-07-ask-view-request.png): a request run to its end in the Run pane, the editor holding the changed text and Undo this request offered.

## Traps

- **The Ask view is not on screen** → it is a section of the Run pane; in a workbench file's arrangement the Run tab is not the active one, so a shot must open it first (a plain Bench file's page shows it beside the editor). (confirmed 2026-12-07)
- **`sleepy shot` takes the box's words as `<selector>=<value>`** → one `--fill` argument, not two. (confirmed 2026-12-07)

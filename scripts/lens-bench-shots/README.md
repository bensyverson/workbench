# lens-bench-shots: drive a bundled workbench page in headless WebKit

Captures the screenshots of [the Lens Bench screenshots findings](../../project/2026-12-07-lens-bench-screenshots-findings.md). `sleepy` can click, press and fill but cannot drag or run script, so a scratch copy of the page carries a small driver that does what a person's hand does (a Grip drag, a slider set) and reports back. The driver is a capture harness only; the product page is never changed.

```
cargo build --release --target wasm32-unknown-unknown -p wb-wasm
cargo run -p wb-cli -- bundle examples/lens-bench/lens-bench.bench --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out $D/lb.html
node scripts/lens-bench-shots/build.mjs $D/lb.html $D/page.html
sleepy open file://$D/page.html --name lb --size 1500x950 --file-root $D --wait-for '#lbs-status'
node scripts/lens-bench-shots/cmd.mjs $D lb 'await H.drag(H.qa("[wb-grip]")[0], 14, 0); return H.program(120)'
node scripts/lens-bench-shots/snap.mjs lb project/<name>.png 527 37 973 450   # x y w h, optional
```

`$D` is a scratch folder (absolute); `sleepy` needs the sandbox off (`project/agents/harness.md`).

| File | What |
|---|---|
| `driver.mjs` | injected into the page: polls `cmd.json` beside it (sleepy's `--file-root` lets a `file:` page fetch it), runs each new command's `code` as an async function body with the helpers `H` (`drag`, `set`, `tab`, `pane`, `program`, `ctl`, `q`, `qa`, `sleep`), and writes `<id> <json>` to `#lbs-status` |
| `build.mjs` | copies a `wb bundle` page and injects the driver |
| `cmd.mjs` | `cmd.mjs <dir> <session> '<code>'`: writes the next command and prints its result |
| `snap.mjs`, `shrink.mjs` | one `sleepy shot`, cropped and re-encoded as a 216-color palette PNG (a page of flat panels and text is 5 to 70 KB) |

## Traps

- **`sleepy eval` is refused in a worktree-isolated agent** → use the driver above; its command code goes in `cmd.json`, which the page runs. (confirmed 2026-12-07)
- **A synthetic `input` on the editor's `textarea` (the driver's way to paste) leaves the views on the last text until a real key arrives** → follow it with `sleepy press --selector .wb-ta --text ' ' Backspace` while the Editor tab is shown (a hidden textarea takes no focus). (confirmed 2026-12-07)
- **`sleepy click` on an Export button navigates the session to the file** (headless WebKit follows the download link) → take the shot of the file text, then reopen the session. (confirmed 2026-12-07)
- **A driver `click()` on a Control's button did nothing; a `sleepy click` at its coordinates worked** → press buttons with `sleepy click --at`; set sliders, selects and radios from the driver. (confirmed 2026-12-07)
- **The driver's `drag` fires synthetic pointer events with pointer id 7** → the page's `setPointerCapture` fails and the drag lasts while the pointer stays over the handle, which is what `web/dom.js` expects of a synthetic pointer. (confirmed 2026-12-07)
- **A `sleepy shot` taken straight after a click that shows a tab for the first time is blank in about half the runs, and the next shot paints** (leaf `tR3tcr`: the Grotesk Kerning tab; the DOM is whole, a Specimen tab shown first is never blank) → shoot a moment after the click (0.15 s was enough in 8 of 8), or keep a `requestAnimationFrame` loop running; Brave's screenshot of the same click is never blank. A headless-WebKit snapshot taken before its first paint of the new pane, not the page. (confirmed 2026-12-11)

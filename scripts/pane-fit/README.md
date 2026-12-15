# scripts/pane-fit: does a uniform frame fill its pane, in a real browser

Leaf `yhCfpP` ([the DMG book comparison](../../project/2026-12-15-dmg-book-compare.md)): the DMG screen stayed about 260 px tall in a 398 px pane at 1400x900, because `web/host.css` gave every framed view a 2 : 1 box and a uniform frame is fitted inside that box. `check.js` loads a bundled page in headless Brave (`scripts/host-conformance/chromium.js`), waits for the framed views, and prints each pane's room (inside its padding), its view box and the frame svg's rect. A `uniform` row fails when its box is under 98% of the room on either axis. The CSS rules themselves are held by `web/test/host-css-views.test.mjs` in `npm test`; this is the check in a browser.

```sh
cargo build -p wb-cli --release
cargo build -p wb-wasm --target wasm32-unknown-unknown --release
target/release/wb bundle examples/dmg/snake.bench --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out <abs>/dmg.html
node scripts/pane-fit/check.js <abs>/dmg.html 1400x900
```

`wb` embeds `web/host.css` at build time, so rebuild `wb` after a CSS edit. Needs Brave, Chrome or Chromium (`WB_CHROME`), and the sandbox off. Checked 2026-12-15 on `examples/dmg/snake.bench` (160 by 144) and `examples/designed-camera/designed-camera.bench` (the `film` and `section` frames, in a composed page's wrapped panes).

## Traps

- **The viewport is shorter than `--window-size`** (headless Chromium's chrome takes 137 px of height) → `check.js` asks for the window 137 px taller and prints the real `innerWidth x innerHeight`. (confirmed 2026-12-15)
- **The frame svg's rect is the geometry's bounds for a vector drawing, not the fitted drawing** → trust `box` against `room`; `drawn` reads true only for a picture (a canvas in a `foreignObject`). (confirmed 2026-12-15)

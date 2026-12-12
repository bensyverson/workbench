# scripts/canvas-limit: the largest canvas a browser draws

`probe.html` makes canvases of many sizes, puts one red pixel at the last corner with `putImageData` (the page's own call for an image node), reads it back, and prints JSON: the largest width at height 1 (`wide`), the largest height at width 1 (`tall`) by bisection up to 16,777,216, and a ladder of sides at four fixed areas. It backs the side cap `MAX_SIDE` in `crates/wb-ui/src/image.rs` (leaf `4GB33m`, `bench/VIEWS.md` `[image.size]`).

```
node scripts/canvas-limit/chrome.mjs [<browser binary>]     # Chrome or Brave over DevTools; default Brave
sleepy dom file://$PWD/scripts/canvas-limit/probe.html      # WebKit (read #out)
```

Result, 2026-12-11, M5 Pro, macOS: headless Brave (Chromium 159, software canvas) `wide` = `tall` = 65535, 65536 by 1 and every area's 65536-side and wider shapes fail, 32767 and 32768 draw; `sleepy` (WebKit) draws 16,777,216 by 1 and by 16,777,216 at every area. Not measured: Firefox (not installed; documented limit 32767), iOS Safari, Chrome with GPU-backed canvas.

## Traps

- **Headless Brave with `--dump-dom` never exits** → drive it over `--remote-debugging-port` as `chrome.mjs` does; run with the sandbox off (`project/agents/harness.md`). (confirmed 2026-12-11)

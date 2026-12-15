// A bundled page's framed views, measured in a real Chromium-family browser (Brave here): does each uniform-frame drawing fill its pane's room?
// Usage: node scripts/pane-fit/check.js <page.html> [<width>x<height>]   (default 1400x900, the page's own viewport)
// Exit 1 when a uniform frame's box is smaller than its pane's room by more than 2% on either axis, or when no framed view was found.

import { readFileSync } from "node:fs";
import { runChromium } from "../host-conformance/chromium.js";

/** The slack headless Chromium's window chrome takes from `--window-size`: the viewport is shorter than the window, so the window is made taller. */
const WINDOW_CHROME_HEIGHT = 137;

/** Runs in the page: waits for a framed view, then reports the rects of each framed pane's boxes. */
const PROBE = `
<pre id="pane-fit-result" style="display:none"></pre>
<script>
(async () => {
  const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
  const rect = (e) => { const b = e.getBoundingClientRect(); return { w: b.width, h: b.height }; };
  for (let i = 0; i < 200 && !document.querySelector(".wb-view svg[wb-layer=frame]"); i++) await sleep(100);
  await sleep(1500);
  const rows = [];
  for (const pane of document.querySelectorAll(".wb-view-pane")) {
    const frame = pane.querySelector("svg[wb-layer=frame]");
    if (!frame) continue;
    const root = frame.parentElement;
    const css = getComputedStyle(pane);
    const room = { w: pane.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight), h: pane.clientHeight - parseFloat(css.paddingTop) - parseFloat(css.paddingBottom) };
    rows.push({ fit: root.getAttribute("wb-fit") ?? "stretch", room, box: rect(frame.closest(".wb-view")), drawn: rect(frame) });
  }
  const out = document.getElementById("pane-fit-result");
  out.textContent = JSON.stringify({ viewport: innerWidth + "x" + innerHeight, rows });
  out.setAttribute("data-done", "ok");
})();
</script>`;

/** @typedef {{ w: number, h: number }} Size */
/** @typedef {{ fit: string, room: Size, box: Size, drawn: Size }} Row */

/**
 * @param {string} html a bundled page
 * @param {string} size the viewport, `<w>x<h>`
 */
export async function measure(html, size) {
  const [w, h] = size.split("x").map(Number);
  const page = html.replace(/<\/body>/, () => PROBE + "</body>");
  const run = await runChromium({ html: page }, { selector: "#pane-fit-result", size: `${w}x${h + WINDOW_CHROME_HEIGHT}`, timeoutMs: 90000 });
  if (run.failed) throw new Error(run.text);
  /** @type {{ viewport: string, rows: Row[] }} */
  const got = JSON.parse(run.text);
  return got;
}

/**
 * A uniform drawing is as big as its pane allows when its box spans the pane's room (inside its padding) on both axes: the page then
 * fits the drawing in the box, meeting one side. (`drawn` is the frame svg's own rect, which is the geometry's bounds for vector
 * drawings, so only a picture's reads as the fitted drawing.)
 */
export function fills(/** @type {Row} */ row) {
  return Math.min(row.box.w / row.room.w, row.box.h / row.room.h) >= 0.98;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [file, size = "1400x900"] = process.argv.slice(2);
  if (!file) throw new Error("usage: node scripts/pane-fit/check.js <page.html> [<width>x<height>]");
  const got = await measure(readFileSync(file, "utf8"), size);
  console.log(`viewport ${got.viewport}`);
  let bad = !got.rows.some((/** @type {Row} */ r) => r.box.w > 0);
  for (const r of got.rows.filter((/** @type {Row} */ r) => r.box.w > 0)) {
    const ok = r.fit !== "uniform" || fills(r);
    bad ||= !ok;
    const f = (/** @type {Size} */ s) => `${Math.round(s.w)}x${Math.round(s.h)}`;
    console.log(`${ok ? "ok  " : "FAIL"} ${r.fit.padEnd(8)} room ${f(r.room)}  box ${f(r.box)}  drawn ${f(r.drawn)}`);
  }
  process.exit(bad ? 1 : 0);
}

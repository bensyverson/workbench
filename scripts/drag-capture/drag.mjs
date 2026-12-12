// A real mouse drag of a card across the columns of the card-board fixture, in headless Brave, to see whether the drag
// survives the preview that moves the card (leaf NMZEzs). `node scripts/drag-capture/drag.mjs <page.html>`; README.md.
// Prints the event order the document saw, the columns during the drag and after the release; exit 1 when the card
// never reached the last column (the drag was lost on the way).
import { launch } from "./cdp.mjs";

const page = process.argv[2];
if (!page) {
  console.error("usage: node scripts/drag-capture/drag.mjs <page.html>");
  process.exit(2);
}
const b = await launch(`file://${page}`);
await b.sleep(8000);
const CARD = '[style*="cursor:grab"]';
const COLUMN = '[style*="min-height"]';
const rects = (sel) => b.ev(`[...document.querySelectorAll('${sel}')].map(c => { const r = c.getBoundingClientRect(); return [c.textContent, r.x, r.y, r.width, r.height]; })`);
const columns = () => b.ev(`[...document.querySelectorAll('${COLUMN}')].map(c => [...c.children].map(k => k.textContent).join(''))`);
await b.ev(`window.__ev = []; for (const t of ['pointerdown', 'pointerup', 'pointercancel', 'gotpointercapture', 'lostpointercapture']) document.addEventListener(t, (e) => window.__ev.push(t + ' x=' + Math.round(e.clientX)), true);`);
const [, x, y, w, h] = (await rects(CARD))[0];
const cols = await rects(COLUMN);
const startX = x + w / 2;
const startY = y + h / 2;
const endX = cols[cols.length - 1][1] + cols[cols.length - 1][3] / 2;
await b.mouse("mouseMoved", startX, startY, { buttons: 0 });
await b.mouse("mousePressed", startX, startY);
for (let i = 1; i <= 12; i++) {
  await b.mouse("mouseMoved", startX + ((endX - startX) * i) / 12, startY + 5, { buttons: 1 });
  await b.sleep(80);
}
const during = await columns();
await b.mouse("mouseReleased", endX, startY + 5);
await b.sleep(500);
const after = await columns();
console.log("columns during the drag", JSON.stringify(during), "after the release", JSON.stringify(after));
console.log("events", JSON.stringify(await b.ev("window.__ev")));
b.close();
const landed = after[after.length - 1].includes("a");
console.log(landed ? "the card reached the last column" : "the drag was lost before the last column");
process.exit(landed ? 0 : 1);

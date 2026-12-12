// What a Chromium-family browser does to a captured pointer when the handle is moved or replaced, with no kit involved
// (capture.html): `node scripts/drag-capture/capture.mjs`; README.md. Prints each mode's log of pointer events.
import { launch } from "./cdp.mjs";

const page = new URL("./capture.html", import.meta.url).href;
// none: the handle stays; move: appendChild to another column; mb: moveBefore; recapture: appendChild, then capture again; recreate: a new element
for (const mode of ["none", "move", "mb", "recapture", "recreate"]) {
  const b = await launch(`${page}?mode=${mode}`);
  await b.sleep(1500);
  await b.mouse("mouseMoved", 60, 50, { buttons: 0 });
  await b.mouse("mousePressed", 60, 50);
  for (const x of [100, 200, 260, 320, 340, 360]) {
    await b.mouse("mouseMoved", x, 55, { buttons: 1 });
    await b.sleep(50);
  }
  await b.mouse("mouseReleased", 360, 55);
  console.log(mode, JSON.stringify(await b.ev("log.filter((l) => !l.startsWith('doc-'))")));
  b.close();
}
process.exit(0);

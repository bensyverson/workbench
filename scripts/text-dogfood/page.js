// Drives a bundled page in headless Brave as a person would: drop a file on the element that takes drops, type into a
// field, and read the drawn DOM back. See README.md.
import { pathToFileURL } from "node:url";
import { launch } from "../drag-capture/cdp.mjs";

/** @typedef {import("./types.js").Browser} Browser */

/**
 * Loads `page` and drops `file` on the first visible element matching `target` (the generated forms hold hidden ones).
 * @param {string} page absolute path of the bundled page
 * @param {string} file absolute path of the file to drop
 * @param {{ target?: string }} [options]
 */
export async function openWithFile(page, file, { target = ".wb-view-pane [data-wb-drop]" } = {}) {
  const b = await launch(pathToFileURL(page).href);
  await b.send("Runtime.enable");
  const box = await until(b, () =>
    b.ev(`(() => { for (const e of document.querySelectorAll(${JSON.stringify(target)})) { const r = e.getBoundingClientRect();
      if (r.width > 0) return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; } return null; })()`),
  );
  const data = { items: [], files: [file], dragOperationsMask: 1 };
  for (const type of ["dragEnter", "dragOver", "drop"]) await b.send("Input.dispatchDragEvent", { type, x: box.x, y: box.y, data });
  await b.sleep(300);
  return b;
}

/**
 * Types `text` into the element matching `field`, replacing what it holds.
 * @param {Browser} b
 * @param {string} field
 * @param {string} text
 */
export async function type(b, field, text) {
  await b.ev(`(() => { const e = document.querySelector(${JSON.stringify(field)}); e.focus(); e.select(); })()`);
  await b.send("Input.insertText", { text });
}

/**
 * Waits for `read` to give the same non-null JSON four times in a row (a sliced search has then settled).
 * @param {Browser} b
 * @param {() => Promise<unknown>} read
 */
export async function settled(b, read, { timeoutMs = 60000 } = {}) {
  let last;
  let same = 0;
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    const got = JSON.stringify(await read());
    same = got === last && got !== "null" ? same + 1 : 0;
    if (same >= 3) return JSON.parse(got);
    last = got;
    await b.sleep(250);
  }
  throw new Error(`the page did not settle within ${timeoutMs} ms; last read ${last}`);
}

/**
 * @param {Browser} b
 * @param {() => Promise<any>} read
 */
async function until(b, read, timeoutMs = 20000) {
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    const got = await read();
    if (got) return got;
    await b.sleep(100);
  }
  throw new Error(`timed out after ${timeoutMs} ms`);
}

// A design change sent to the gallery's type face and lens bench (`--input`), neither a game: a param, a Control with
// `to`, a surface's radius.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { open, play, exitOf, format, BadRequest } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { readListed, servedRoot } from "../../../scripts/wb/package-files.js";

/** @param {string} folder @param {string} name  a gallery composition and its one package */
async function gallery(folder, name) {
  const dir = fileURLToPath(new URL(`../../../examples/gallery/${folder}`, import.meta.url));
  const glue = { path: "workbench.js", text: readFileSync(join(dir, "workbench.js"), "utf8") };
  const read = await readListed(join(dir, name), servedRoot(dir));
  return open({ glue, packages: { [name]: read.files } }, ENV);
}

/** @param {Awaited<ReturnType<typeof play>>} r @returns {any} */
const tapped = (r) => /** @type {any} */ (r.read?.taps?.[0]).value;

/** @param {Promise<unknown>} playing @param {RegExp} message @param {RegExp} remedy */
const refused = (playing, message, remedy) => assert.rejects(playing, (/** @type {any} */ e) => {
  assert.ok(e instanceof BadRequest, String(e));
  assert.match(e.message, message);
  assert.match(e.remedy, remedy);
  return true;
});

test("a type face's width is set, by its param, and its advances change", async () => {
  const opened = await gallery("grotesk", "grotesk");
  const options = { seconds: 0.1, taps: ["regular.out.metrics"] };
  const plain = tapped(await play(opened, options, ENV));
  const wide = await play(opened, { ...options, inputs: ["0:regular.param.width=1.5"] }, ENV);
  assert.ok(tapped(wide).advance[10] > plain.advance[10] * 1.2, JSON.stringify([plain.advance[10], tapped(wide).advance[10]]));
  assert.equal(exitOf(wide), 0, format(wide));
  await refused(play(opened, { inputs: ["0:regular.param.width=3"] }, ENV), /inside 0\.6\.\.1\.7/, /0:regular\.param\.width=1\.7/);
});

test("a lens's f-number is set, by param or Control, and a surface's radius edited", async () => {
  const opened = await gallery("lens-bench", "lensbench");
  const options = { seconds: 0.1, taps: ["sonnar.out.camera"] };
  const plain = tapped(await play(opened, options, ENV));
  const byParam = tapped(await play(opened, { ...options, inputs: ["0:sonnar.param.fnumber=4"] }, ENV));
  const byControl = tapped(await play(opened, { ...options, inputs: ['0:page.out.sonnar.fnumber={"value":4}'] }, ENV));
  assert.ok(byParam.aperture !== plain.aperture, JSON.stringify([plain, byParam]));
  assert.deepEqual(byControl, byParam);
  const bent = await play(opened, { ...options, inputs: ["0:sonnar.arg.sonnar.surface#0:0.radius=70"] }, ENV);
  assert.notEqual(tapped(bent).focal, plain.focal);
  // the views' check is handed a log of texts its session never installed
  assert.deepEqual(bent.diagnostics.filter((d) => d.code === "W009"), []);
  await refused(play(opened, { inputs: ["0:sonnar.arg.sonnar.surface#0:0.radus=70"] }, ENV), /no call of part sonnar's Program|no such/, /sonnar\.arg\.sonnar\.surface#\d:0\./);
});

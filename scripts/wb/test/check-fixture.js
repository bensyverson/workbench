// The step sequencer's package with what `wb check` plays and runs added to it (an example, a test), and a package with
// no runtime, as a language that is only built has.

import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { duo, edit } from "./fixture.js";
import { hashText, textOf, MANIFEST_PATH } from "../../../kit/package/index.js";

/** @typedef {import("./fixture.js").Files} Files */

export const EXAMPLE = "examples/loop.js";

const LOOP = `import { keys } from "../keys.grammar.js";

export default ($) => keys("loop").step(60, 0.9).step(64, 0.6).step(67, 0.8).step(72, 0.5);
`;

/**
 * The sequencer's package with an example, and a test of it when `tests` gives one.
 * @param {{ edits?: string[][], tests?: unknown[], example?: string }} [more] @returns {Promise<Files>}
 */
export async function sequencer({ edits = [], tests, example = LOOP } = {}) {
  const files = await edit((await duo()).packages.keys, edits);
  const manifest = JSON.parse(/** @type {string} */ (textOf(files[MANIFEST_PATH])));
  files[EXAMPLE] = example;
  manifest.files[EXAMPLE] = await hashText(example);
  manifest.examples = [EXAMPLE];
  if (tests) manifest.tests = tests;
  files[MANIFEST_PATH] = JSON.stringify(manifest, null, 2);
  return files;
}

/** The sequencer's package as a language with no runtime and no views: it is built, never played. */
export async function silent() {
  const files = await sequencer();
  const manifest = JSON.parse(/** @type {string} */ (textOf(files[MANIFEST_PATH])));
  for (const path of ["keys.runtime.js", "keys.ui.js", "keys-roll.js"]) {
    delete files[path];
    delete manifest.files[path];
  }
  delete manifest.entry.runtime;
  delete manifest.entry.ui;
  delete manifest.modules;
  files[MANIFEST_PATH] = JSON.stringify(manifest, null, 2);
  return files;
}

/** The files written into a new temporary folder, under `name`. @param {string} name @param {Files} files @returns {string} the folder that holds `name` */
export function packageDir(name, files) {
  const dir = mkdtempSync(join(tmpdir(), "wb-pkg-"));
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(dirname(join(dir, name, path)), { recursive: true });
    writeFileSync(join(dir, name, path), content);
  }
  return dir;
}

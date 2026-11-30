// The wb tests' composition, which is not a game: the workbench trial's step sequencer (`keys`) playing its FM voice
// (`voice`), copied from the trial's frozen packages, with faults planted by editing the copy and hashing it again.

import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../pkg/dir.js";
import { hashText, textOf, MANIFEST_PATH } from "../../../kit/package/index.js";

/** @typedef {Record<string, string | Uint8Array>} Files */

const PACKAGES = fileURLToPath(new URL("../../workbench-trial/fixtures/packages", import.meta.url));

export const GLUE = `import { workbench, page } from "kit/workbench";
import { voice } from "voice";
import { keys } from "keys";

export default () => {
  const lead = voice("lead").param("cutoff", { value: 1200, min: 20, max: 2000 });
  const seq = keys("seq").step(60, 0.9).step(64, 0.6).step(67, 0.8).step(72, 0.5);
  return workbench("duo").part(lead).part(seq)
    .wire(seq.out.played, lead.in.note, { rename: { key: "pitch", velocity: "level" } })
    .wire(page.out.depth, lead.in.depth)
    .show({ tabs: [lead.view.face, seq.view.roll] });
};
`;

/** A second push past the max of 1, on the sixth beat: N002 at T = 5/4. */
export const SECOND_PUSH = ["keys.runtime.js", "return { ...s, beat: s.beat + 1, at };", "if (s.beat === 5) events.played.push({ key: 1, velocity: 1 });\n    return { ...s, beat: s.beat + 1, at };"];

/**
 * Replaces `[path, from, to]` in a package and hashes the file again, as `scripts/pkg/hash.js` would.
 * @param {Files} files @param {string[][]} edits @returns {Promise<Files>}
 */
export async function edit(files, edits) {
  const out = { ...files };
  const manifest = JSON.parse(/** @type {string} */ (textOf(out[MANIFEST_PATH])));
  for (const [path, from, to] of edits) {
    const text = /** @type {string} */ (textOf(out[path]));
    if (!text.includes(from)) throw new Error(`the fixture's ${path} no longer holds ${from}`);
    out[path] = text.replace(from, to);
    manifest.files[path] = await hashText(/** @type {string} */ (out[path]));
  }
  out[MANIFEST_PATH] = JSON.stringify(manifest, null, 2);
  return out;
}

/**
 * The composition's source as `open` takes it.
 * @param {{ keys?: string[][], voice?: string[][], glue?: string }} [faults]
 */
export async function duo(faults = {}) {
  return {
    glue: { path: "duo.js", text: faults.glue ?? GLUE },
    packages: {
      voice: await edit(readPackageDir(join(PACKAGES, "voice")), faults.voice ?? []),
      keys: await edit(readPackageDir(join(PACKAGES, "keys")), faults.keys ?? []),
    },
  };
}

/**
 * The composition written into a new temporary folder: `duo.js` and its two package folders.
 * @param {Parameters<typeof duo>[0]} [faults] @returns {Promise<string>} the folder
 */
export async function duoDir(faults) {
  const source = await duo(faults);
  const dir = mkdtempSync(join(tmpdir(), "wb-duo-"));
  writeFileSync(join(dir, source.glue.path), source.glue.text);
  for (const [name, files] of Object.entries(source.packages)) {
    for (const [path, content] of Object.entries(files)) {
      mkdirSync(dirname(join(dir, name, path)), { recursive: true });
      writeFileSync(join(dir, name, path), content);
    }
  }
  return dir;
}

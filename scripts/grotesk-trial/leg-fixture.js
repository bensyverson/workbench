// The tests' leg folders: a copy of the reference leg with edits applied, its package rehashed. The reference is never
// a leg's input.

import { appendFile, cp, mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { hashDir } from "../pkg/dir.js";

let made = 0;

export const REFERENCE = fileURLToPath(new URL("./fixtures/leg", import.meta.url));

/** @typedef {Record<string, Array<[string, string]>>} Edits  file (relative to the leg) -> [old, new] pairs, each `old` found exactly once */

/**
 * A fresh leg folder.
 * @param {Edits} [edits]
 * @param {{ remove?: string[], write?: Record<string, string> }} [o]  files to delete, files to write
 * @returns {Promise<string>}  the folder; remove it with `dropLeg`
 */
export async function makeLeg(edits = {}, o = {}) {
  const dir = await mkdtemp(join(tmpdir(), "grotesk-leg-"));
  await cp(REFERENCE, dir, { recursive: true });
  for (const [file, pairs] of Object.entries(edits)) {
    let text = await readFile(join(dir, file), "utf8");
    for (const [from, to] of pairs) {
      const at = text.indexOf(from);
      if (at < 0 || text.indexOf(from, at + 1) >= 0) throw new Error(`leg-fixture: ${JSON.stringify(from)} is not in ${file} exactly once`);
      text = text.replace(from, () => to);
    }
    await writeFile(join(dir, file), text);
  }
  for (const [file, text] of Object.entries(o.write ?? {})) await writeFile(join(dir, file), text);
  for (const file of o.remove ?? []) await rm(join(dir, file), { force: true });
  // Modules are cached by their text, and a package's UI registers once per Grammar instance: a leg whose files equal
  // an earlier leg's would be handed that leg's UI. A line of its own makes each leg's modules new.
  made += 1;
  for (const e of await readdir(join(dir, "grotesk"))) {
    if (e.endsWith(".js")) await appendFile(join(dir, "grotesk", e), `\n// leg ${process.pid} ${made}\n`);
  }
  await hashDir(join(dir, "grotesk"));
  return dir;
}

/** @param {string} dir */
export const dropLeg = (dir) => rm(dir, { recursive: true, force: true });

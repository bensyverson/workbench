// The tests' leg folders: a copy of the reference leg (fixtures/leg, with its account saved as REPORT.md) with edits
// applied and the package hashed again. The reference is never a leg's input.

import { copyFileSync, cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { hashDir } from "../pkg/dir.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));

/** @typedef {[path: string, from: string, to: string] | [path: string, change: (text: string) => string]} Edit */

/** @type {string[]} */
const made = [];

/**
 * A fresh copy of the reference leg with `edits` applied (each `[path, from, to]`, or `[path, change]`: the folder's
 * file, which must hold `from`), and the package hashed again.
 * @param {Edit[]} [edits] @returns {Promise<string>} the folder
 */
export async function legWith(edits = []) {
  const dir = mkdtempSync(join(tmpdir(), "synth-leg-"));
  made.push(dir);
  cpSync(join(HERE, "fixtures/leg"), dir, { recursive: true });
  copyFileSync(join(HERE, "fixtures/account.fixture.md"), join(dir, "REPORT.md"));
  for (const edit of edits) {
    const path = join(dir, edit[0]);
    const text = readFileSync(path, "utf8");
    if (edit.length === 2) { writeFileSync(path, edit[1](text)); continue; }
    if (!text.includes(edit[1])) throw new Error(`the fixture's ${edit[0]} no longer holds ${edit[1]}`);
    writeFileSync(path, text.replace(edit[1], edit[2]));
  }
  await hashDir(join(dir, "synth"));
  return dir;
}

/** Removes every folder `legWith` made. */
export function cleanLegs() {
  for (const d of made.splice(0)) rmSync(d, { recursive: true, force: true });
}

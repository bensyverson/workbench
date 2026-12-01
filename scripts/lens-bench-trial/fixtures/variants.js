// Test support: a copy of the reference leg with edits applied, for the checker's tests of what it must refuse. Each
// edit is a text replacement that must find its text, so a test cannot pass by editing nothing.

import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { hashDir } from "../../pkg/dir.js";

export const REF = new URL("./ref/", import.meta.url).pathname;

/**
 * @typedef {{ file: string, from: string | RegExp, to: string, all?: boolean }} Edit
 * `file` is relative to the leg folder, e.g. `bench/bench.ui.js` or `workbench.js`.
 */

/**
 * A fresh copy of the reference leg with `edits` applied and the package hashed again.
 * @param {Edit[]} edits
 * @returns {Promise<{ dir: string, done: () => void }>}
 */
export async function variant(edits) {
  const dir = mkdtempSync(join(tmpdir(), "lens-bench-variant-"));
  cpSync(REF, dir, { recursive: true });
  for (const e of edits) {
    const path = join(dir, e.file);
    const text = readFileSync(path, "utf8");
    const hit = typeof e.from === "string" ? text.includes(e.from) : e.from.test(text);
    if (!hit) throw new Error(`variant: ${e.file} does not contain ${e.from}`);
    writeFileSync(path, typeof e.from === "string" ? text.split(e.from).join(e.to) : text.replace(e.from, e.to));
  }
  await hashDir(join(dir, "bench"));
  return { dir, done: () => rmSync(dir, { recursive: true, force: true }) };
}

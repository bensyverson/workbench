// Leg folders for the tests: a copy of the reference leg, with edits applied, rehashed so the kit loads it.

import { copyFileSync, cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { hashDir } from "../../pkg/dir.js";

export const REFERENCE = new URL("../fixtures/reference-leg/", import.meta.url).pathname;

/**
 * @typedef {{ file: string, from: string, to: string }} Edit  `from` must occur in `file` (a path in the leg folder)
 * @param {Edit[]} [edits] @param {{ rehash?: boolean, add?: Record<string, string> }} [options]  `add`: new files by path
 * @returns {Promise<string>} the new leg folder
 */
export async function legWith(edits = [], options = {}) {
  const dir = mkdtempSync(join(tmpdir(), "playground-leg-"));
  cpSync(REFERENCE, dir, { recursive: true });
  // the reference leg's report lives beside the leg, so no file of the fixture is named REPORT.md
  copyFileSync(new URL("../fixtures/reference-leg-notes.md", import.meta.url), join(dir, "REPORT.md"));
  for (const e of edits) {
    const path = join(dir, e.file);
    const text = readFileSync(path, "utf8");
    if (!text.includes(e.from)) throw new Error(`the edit's text is not in ${e.file}: ${e.from}`);
    writeFileSync(path, text.replace(e.from, e.to));
  }
  for (const [file, text] of Object.entries(options.add ?? {})) writeFileSync(join(dir, file), text);
  if (options.rehash !== false) await hashDir(join(dir, "calc"));
  return dir;
}

/** The codes of a result's errors. @param {{ diagnostics: Array<{ code: string, severity: string }> }} r */
export const codesOf = (r) => [...new Set(r.diagnostics.filter((d) => d.severity === "error").map((d) => d.code))];

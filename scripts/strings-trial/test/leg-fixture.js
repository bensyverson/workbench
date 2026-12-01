// Leg folders for the tests: the scaffold of a task with a reference Program (kept only under fixtures/, which no leg is given) laid over
// it, edits applied, rehashed so the kit loads it, and a REPORT.md that passes.

import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { hashDir } from "../../pkg/dir.js";

const HERE = new URL(".", import.meta.url).pathname;
export const SCAFFOLD = (/** @type {"p" | "g"} */ task) => join(HERE, "..", "scaffold", task);
export const PACKAGE = { p: "exprlang", g: "wordlay" };

export const GOOD_REPORT = `# Report

## Difficulty
Medium: the kit's pages were enough, and the checker said what was wrong each time.

## What I built
A tokenizer and a parser in the kernel, an arena of nodes, and a loop that evaluates it.

## What I guessed
I guessed that a helper may be called from inside a loop in another helper; it worked.

## Where the docs or rules misled me
Nothing misled me in the pages I read, though the list typing took a few tries.

## Where the kit stopped me
Nothing stopped me beyond the first push typing a list.

## Kit gaps
None found while building this.

## Checker runs
Three runs.
`;

/**
 * @typedef {{ file: string, from: string, to: string }} Edit  `from` must occur in `file` (a path in the leg folder)
 * @param {"p" | "g"} task @param {Edit[]} [edits] @param {{ program?: string, report?: string | null, add?: Record<string, string> }} [options]
 * @returns {Promise<string>} the new leg folder
 */
export async function legWith(task, edits = [], options = {}) {
  const dir = mkdtempSync(join(tmpdir(), `strings-leg-${task}-`));
  cpSync(SCAFFOLD(task), dir, { recursive: true });
  cpSync(join(HERE, "..", "fixtures", `${task}-ref`, "workbench.js"), join(dir, "workbench.js"));
  if (options.report !== null) writeFileSync(join(dir, "REPORT.md"), options.report ?? GOOD_REPORT);
  for (const e of edits) {
    const path = join(dir, e.file);
    const text = readFileSync(path, "utf8");
    if (!text.includes(e.from)) throw new Error(`the edit's text is not in ${e.file}: ${e.from}`);
    writeFileSync(path, text.replace(e.from, e.to));
  }
  for (const [file, text] of Object.entries(options.add ?? {})) writeFileSync(join(dir, file), text);
  await hashDir(join(dir, PACKAGE[task]));
  return dir;
}

/** The codes of a result's errors. @param {{ diagnostics: Array<{ code: string, severity: string }> }} r */
export const codesOf = (r) => [...new Set(r.diagnostics.filter((d) => d.severity === "error").map((d) => d.code))];

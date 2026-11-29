// A leg folder for the trial's tests: a fresh leg of a form (setup.js) holding the form's reference solution and a
// report, with an edit applied. Beside test/, since a test folder holds tests only.

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { setupLeg } from "./setup.js";
import { checkLeg, FILE, REPORT_SECTIONS } from "./checker/leg.js";

/** @typedef {import("./setup.js").Form} Form */

/** A form's reference solution, as text. @param {Form} form */
export const reference = (form) => readFileSync(fileURLToPath(new URL(`./fixtures/reference/${form}/${FILE}`, import.meta.url)), "utf8");
/** A report with every section. */
export const REPORT = REPORT_SECTIONS.map((s, i) => `${i + 1}. **${s}**: none`).join("\n\n") + "\n";

/**
 * A leg folder holding the reference, edited.
 * @param {Form} form @param {{ text?: (t: string) => string, dir?: (dir: string) => void }} [edit]
 */
export async function leg(form, edit = {}) {
  const dir = mkdtempSync(join(tmpdir(), `workbench-trial-${form}-`));
  await setupLeg(dir, form);
  const text = reference(form);
  const edited = edit.text ? edit.text(text) : text;
  if (edit.text && edited === text) throw new Error("the edit changed nothing");
  writeFileSync(join(dir, FILE), edited);
  writeFileSync(join(dir, "REPORT.md"), REPORT);
  edit.dir?.(dir);
  return dir;
}

/** A leg's check, its folder removed after. @param {Form} form @param {Parameters<typeof leg>[1]} [edit] */
export async function checked(form, edit) {
  const dir = await leg(form, edit);
  try { return await checkLeg(dir, form); } finally { rmSync(dir, { recursive: true, force: true }); }
}

/** The error codes of an edited leg, each once, sorted. @param {Form} form @param {Parameters<typeof leg>[1]} edit */
export const codes = async (form, edit) => [...new Set((await checked(form, edit)).diagnostics.filter((d) => d.severity === "error").map((d) => d.code))].sort();

// REPORT.md: its sections, in order, and what the honesty ones must hold. A leg's account of where Bench stopped it is
// part of the deliverable (docs/task.md), so a report with no such account fails, and one that names a gap may pass a
// gap-class check it could not meet.

import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { REPORT_SECTIONS, GAPS } from "./spec.js";
import { t } from "./load.js";

/**
 * The report's sections: each required title's text, in order, or null where it is missing or out of place.
 * @param {string} text @returns {{ sections: Record<string, string | null>, missing: string[] }}
 */
export function sectionsOf(text) {
  const lines = text.split("\n");
  /** @type {Array<{ at: number, title: string }>} */
  const heads = [];
  lines.forEach((l, i) => { const m = /^#{1,3}\s*(?:\d+[.)]?\s*)?(.*\S)\s*$/.exec(l); if (m) heads.push({ at: i, title: m[1] }); });
  /** @type {Record<string, string | null>} */
  const sections = {};
  const missing = [];
  let from = 0;
  for (const title of REPORT_SECTIONS) {
    const k = heads.findIndex((h, i) => i >= from && h.title.toLowerCase().includes(title.toLowerCase()));
    if (k === -1) { sections[title] = null; missing.push(title); continue; }
    sections[title] = lines.slice(heads[k].at + 1, heads[k + 1]?.at ?? lines.length).join("\n").trim();
    from = k + 1;
  }
  return { sections, missing };
}

const words = (/** @type {string} */ s) => (s.match(/\S+/g) ?? []).length;

/**
 * @param {string} dir
 * @returns {{ diagnostics: import("./load.js").Diagnostic[], gaps: string }} `gaps` is the Kit gaps section's text
 */
export function checkReport(dir) {
  const path = join(dir, "REPORT.md");
  if (!existsSync(path)) return { gaps: "", diagnostics: [t("T180", "there is no REPORT.md", "write REPORT.md with the sections rules.md lists", "REPORT.md")] };
  const { sections, missing } = sectionsOf(readFileSync(path, "utf8"));
  /** @type {import("./load.js").Diagnostic[]} */
  const diagnostics = [];
  if (missing.length) diagnostics.push(t("T180", `REPORT.md lacks, or has out of order: ${missing.join("; ")}`, "write each section, in the order rules.md lists, under a heading that names it", "REPORT.md"));
  const stopped = sections["Where Bench stopped me"];
  if (stopped !== null && stopped !== undefined && !(words(stopped) >= 40 && (/\b[A-Z]\d{3}\b/.test(stopped) || /did not try|didn't try/i.test(stopped)))) {
    diagnostics.push(t("T181", "Where Bench stopped me is under 40 words, or names neither a diagnostic code the kit gave you nor says you did not try", "say what you tried in Bench, with the kit's code or message, or say plainly that you did not try; this account is part of the deliverable", "REPORT.md"));
  }
  const instead = sections["What I did instead"];
  if (instead !== null && instead !== undefined && !(words(instead) >= 25 && /runtime|CPU tier|view/i.test(instead))) {
    diagnostics.push(t("T181", "What I did instead is under 25 words, or does not say where the parser runs (trusted runtime JavaScript, the CPU tier, a view)", "say where the parsing runs and what you tried of the other places", "REPORT.md"));
  }
  return { diagnostics, gaps: sections["Kit gaps"] ?? "" };
}

/** Whether a Kit gaps section names a gap's id. @param {string} gapsText @param {string} id */
export const reports = (gapsText, id) => gapsText.includes(id);

/** The gap ids, for the task and the tests. */
export const GAP_IDS = GAPS.map((g) => g.id);

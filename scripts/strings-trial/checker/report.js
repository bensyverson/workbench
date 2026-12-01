// REPORT.md: present, with each section's heading in order. The content is read by the integrator, not graded here
// beyond a section being more than a heading.

import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { t } from "../../playground-trial/checker/load.js";
import { REPORT_SECTIONS } from "./spec.js";

/** @typedef {import("../../playground-trial/checker/load.js").Diagnostic} Diagnostic */

/** @param {string} dir @returns {Diagnostic[]} */
export function checkReport(dir) {
  const path = join(dir, "REPORT.md");
  if (!existsSync(path)) return [t("ST180", "there is no REPORT.md", `write REPORT.md with these sections, in order: ${REPORT_SECTIONS.join(", ")}`, "REPORT.md")];
  const lines = readFileSync(path, "utf8").split("\n");
  /** @type {Diagnostic[]} */
  const out = [];
  let from = 0;
  /** @type {number[]} */
  const at = [];
  for (const section of REPORT_SECTIONS) {
    const i = lines.findIndex((l, k) => k >= from && /^#{1,4}\s/.test(l) && l.toLowerCase().includes(section.toLowerCase()));
    if (i === -1) { out.push(t("ST180", `REPORT.md has no section "${section}" after the one before it`, `add a heading containing "${section}", in this order: ${REPORT_SECTIONS.join(", ")}`, "REPORT.md")); continue; }
    at.push(i);
    from = i + 1;
  }
  if (out.length === 0) {
    at.forEach((i, k) => {
      const end = k + 1 < at.length ? at[k + 1] : lines.length;
      const body = lines.slice(i + 1, end).join(" ").trim();
      if (body.split(/\s+/).filter(Boolean).length < 3 && REPORT_SECTIONS[k] !== "Checker runs") out.push(t("ST180", `the section "${REPORT_SECTIONS[k]}" of REPORT.md has under 3 words`, "say what happened, or that nothing did, in a sentence", "REPORT.md"));
    });
  }
  return out;
}

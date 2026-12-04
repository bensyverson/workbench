// The house exit codes (project/agents/cli-design.md) and how vendor.js and notices.js say what went wrong. A message may
// quote a package or a workbench file, so what could overwrite or reorder a terminal's line is spelled out.

import { visible } from "../../kit/package/index.js";

export const EXIT = Object.freeze({ ok: 0, no: 1, usage: 2, conflict: 3, target: 4, environment: 5 });

/** @param {number} code @param {string} message @param {string} fix @returns {number} */
export function fail(code, message, fix) {
  console.error(`error: ${visible(message)}\n  fix: ${visible(fix)}`);
  return code;
}

/** Package diagnostics, each with its fix; `label` names the package when there are several. @param {(import("../../kit/package/package.js").PackageDiagnostic & { label?: string })[]} diagnostics */
export const linesOf = (diagnostics) => diagnostics.map((d) => `${visible(`${d.label ? `${d.label}: ` : ""}${d.code} ${d.message}`)}\n  fix: ${visible(d.fix)}`).join("\n");

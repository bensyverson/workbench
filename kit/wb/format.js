// A report as the rows both faces print, as the `--json` envelope, and as an exit status.

import { readRows } from "./read-rows.js";

/** @typedef {import("./play.js").Report} Report */

/** Each error code `wb` answers with, and its exit status. */
export const ERRORS = Object.freeze({ bad_request: 2, wall_guard: 3, source_unreadable: 4, does_not_build: 4, internal: 5 });

/** @typedef {keyof typeof ERRORS} ErrorCode */
/** @typedef {{ ok: false, error: { code: ErrorCode, exit: number, message: string, remedy: string }, result?: unknown, warnings: string[] }} Failure */
/** @typedef {{ ok: true, result: unknown, warnings: string[] } | Failure} Envelope */

/** @param {ErrorCode} code @param {string} message @param {string} remedy @param {unknown} [result] @returns {Failure} */
export function failure(code, message, remedy, result) {
  return { ok: false, error: { code, exit: ERRORS[code], message, remedy }, ...(result === undefined ? {} : { result }), warnings: [] };
}

/** A failure as the lines a face prints beside its rows. @param {Failure} f */
export const errorRows = (f) => `wb: ${f.error.code}: ${f.error.message}\nremedy: ${f.error.remedy}\n`;

/**
 * `ok` when the play ran to its end, whatever it found; an error when the target did not build or the guard cut it.
 * @param {Report} report @returns {Envelope}
 */
export function envelope(report) {
  if (report.played === null && report.unrunnable) return failure("does_not_build", `${report.target} cannot be played: ${noRuntime(report.unrunnable)}`, "name a runtime module in the manifest's entry.runtime, or check it instead", report);
  if (report.played === null) return failure("does_not_build", `${report.target} does not build, so nothing was played`, "fix the diagnostics listed, then run it again", report);
  if (report.played.cut === "wall_guard") return failure("wall_guard", `the play of ${report.target} reached its wall-clock guard`, "raise --wall-guard <seconds>, or play less with --for <seconds>", report);
  return { ok: true, result: report, warnings: [] };
}

/** 0: played, and no error. 1: an error was found. Otherwise the envelope's. @param {Report} report */
export function exitOf(report) {
  const e = envelope(report);
  if (!e.ok) return e.error.exit;
  return report.diagnostics.some((d) => d.severity === "error") ? 1 : 0;
}

/** @param {number} n @param {string} word */
const count = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** Why a target that built was not played. @param {string[]} packages */
export const noRuntime = (packages) => `package ${packages.join(", ")} has no runtime`;

/** The last row, which always says what was played. @param {Report} report */
function lastRow(report) {
  const errors = report.diagnostics.filter((d) => d.severity === "error").length;
  const warnings = report.diagnostics.length - errors;
  const p = report.played;
  if (p === null) return report.unrunnable ? `not played: ${noRuntime(report.unrunnable)}` : `not played: the workbench did not build (${count(errors, "error")})`;
  const short = p.cut === "wall_guard" ? " (cut by the wall guard)" : p.cut === "halted" ? " (the page halted)" : "";
  const time = p.seconds === null ? `${p.inputs ? "the instants at 0 and the inputs' stamps" : "the instant at 0"} (the clock is "none")` : `${+p.seconds.toFixed(3)} s${p.cut ? ` of ${p.of} s` : ""}`;
  const unrun = report.views.filter((v) => !v.checked).length;
  const found = [count(errors, "error"), ...(warnings ? [count(warnings, "warning")] : []), ...(unrun ? [`${count(unrun, "view")} not run`] : [])];
  return `played ${time}${short}, seed ${p.seed}, ${p.inputs ? count(p.inputs, "input") : "no inputs"}: ${found.join(", ")}`;
}

/**
 * The rows: each diagnostic, the stopped parts then the running ones, each view that did not run, what was read when
 * something was asked (read-rows.js), and what was played.
 * @param {Report} report
 */
export function format(report) {
  const width = (/** @type {string[]} */ names) => Math.max(0, ...names.map((n) => n.length));
  const unrun = report.views.filter((v) => !v.checked);
  const parts = width(report.parts.map((p) => p.name));
  const views = width(unrun.map((v) => v.address));
  return [
    ...report.diagnostics.map((d) => d.text),
    ...report.parts.filter((p) => p.state === "stopped").map((p) => `stopped   ${p.name.padEnd(parts)}   at ${p.at === null ? "init" : `T=${p.at}`}  ${p.code}`),
    ...report.parts.filter((p) => p.state === "running").map((p) => `running   ${p.name}`),
    ...unrun.map((v) => `not run   ${v.address.padEnd(views)}   ${v.why}`),
    ...(report.read ? readRows(report.read) : []),
    lastRow(report),
  ].map((row) => `${row}\n`).join("");
}

// A check's report (check.js) as rows, the --json envelope and an exit status.

import { failure, noRuntime } from "./format.js";

/** @typedef {import("./check.js").CheckReport} CheckReport */

/** @param {number} n @param {string} word */
const count = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** @param {import("./check.js").PackageSummary} p */
function summary(p) {
  if (p.tool) return `a tool: ${count(p.tool.views, "view")}, its previews checked`;
  const { declared, passed } = p.tests;
  const tests = !declared ? "no tests" : passed === null ? `${count(declared, "test")} not run` : `${passed} of ${count(declared, "test")} passed`;
  return [count(p.examples, "example"), count(p.refusals, "refusal"), tests, ...(p.runtime ? [] : ["no runtime: not played"])].join(", ");
}

/** @param {import("./check.js").Played} play @returns {string[]} */
function playRows(play) {
  const p = play.played;
  if (p === null) return [`not played ${play.of}: ${play.unrunnable ? noRuntime(play.unrunnable) : "it does not build"}`];
  const time = p.seconds === null ? `the instant at 0 (the clock is "none")` : `${+p.seconds.toFixed(3)} s`;
  const cut = p.cut === "wall_guard" ? " (cut by the wall guard)" : p.cut === "halted" ? " (the page halted)" : "";
  return [
    `played    ${play.of}: ${time}${cut}, seed ${p.seed}, no inputs`,
    ...play.parts.filter((x) => x.state === "stopped").map((x) => `stopped   ${play.of}: ${x.name} at ${x.at === null ? "init" : `T=${x.at}`}  ${x.code}`),
  ];
}

/** @param {CheckReport} report */
export function formatCheck(report) {
  const width = (/** @type {string[]} */ names) => Math.max(0, ...names.map((n) => n.length));
  const names = width(report.packages.map((p) => p.name));
  const unrun = new Map(report.plays.flatMap((p) => p.views).filter((v) => !v.checked).map((v) => [v.address, v.why]));
  const views = width([...unrun.keys()]);
  const errors = report.diagnostics.filter((d) => d.severity === "error").length;
  const warnings = report.diagnostics.length - errors;
  const found = [count(errors, "error"), ...(warnings ? [count(warnings, "warning")] : []), ...(unrun.size ? [`${count(unrun.size, "view")} not run`] : [])];
  const sent = report.plays.some((p) => p.played) ? "no input was sent" : "nothing was played";
  return [
    ...report.diagnostics.map((d) => d.text),
    ...report.packages.map((p) => `package   ${p.name.padEnd(names)}   ${summary(p)}`),
    ...report.plays.flatMap(playRows),
    ...[...unrun].map(([address, why]) => `not run   ${address.padEnd(views)}   ${why}`),
    ...(report.cut ? ["cut by the wall guard: not everything was run"] : []),
    `checked ${report.target}: ${found.join(", ")}; ${sent}`,
  ].map((row) => `${row}\n`).join("");
}

/** `ok` when the check ran through, whatever it found. @param {CheckReport} report @returns {import("./format.js").Envelope} */
export function checkEnvelope(report) {
  if (report.cut) return failure("wall_guard", `the check of ${report.target} reached its wall-clock guard`, "raise --wall-guard <seconds>, or play less with --for <seconds>", report);
  return { ok: true, result: report, warnings: [] };
}

/** 0: no error. 1: an error, a target that does not build included. @param {CheckReport} report */
export function checkExit(report) {
  const e = checkEnvelope(report);
  if (!e.ok) return e.error.exit;
  return report.diagnostics.some((d) => d.severity === "error") ? 1 : 0;
}

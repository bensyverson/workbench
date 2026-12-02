// The score table and its summary line, as text.

import { summarize } from "./score.js";

/** @import { Row } from "./types.d.ts" */

const HEAD = ["request", "builds", "predicate", "evals", "expectFail", "result"];
/** @param {boolean | null} v @param {string} yes @param {string} no */
const word = (v, yes, no) => (v === null ? "-" : v ? yes : no);

/** @param {Row} r @returns {string[]} */
function cells(r) {
  if (r.state === "missing") return [r.id, "-", "-", "-", r.expectFail ? "expected" : "-", "MISSING"];
  const matched = r.expectFail ? (r.pass ? "UNEXPECTED PASS" : "matched") : "-";
  return [r.id, word(r.builds, "yes", "no"), word(r.pass, "pass", "FAIL"), String(r.evals), matched, r.asExpected ? "ok" : "REGRESSION"];
}

/** @param {Row[]} rows @returns {string[]} */
export function tableLines(rows) {
  const body = [HEAD, ...rows.map(cells)];
  const widths = HEAD.map((_, i) => Math.max(...body.map((row) => row[i].length)));
  const lines = body.map((row) => row.map((c, i) => c.padEnd(widths[i])).join("  ").trimEnd());
  const why = rows.filter((r) => r.why && (r.state === "missing" || !r.asExpected || !r.pass)).map((r) => `  ${r.id}: ${r.why}`);
  const s = summarize(rows);
  const summary = `${s.requests} requests: ${s.scored} scored, ${s.missing} missing; builds ${s.builds}; predicate pass ${s.passed}; `
    + `expectFail matched ${s.matched} of ${s.expectFail}; ${s.regressions} regressions, ${s.unexpectedPasses} unexpected passes`;
  return [...lines, ...(why.length ? ["", "why", ...why] : []), "", summary];
}

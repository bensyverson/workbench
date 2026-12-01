// `node scripts/synth-trial/check.js <leg dir>`: the FM synthesizer trial's checker. SYNTH_TRIAL_LOG appends one JSON
// line per run. Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (the stack goes only to the log),
// 4 the folder is missing.

import { appendFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { checkLeg } from "./checker/leg.js";
import { CODES } from "./checker/rules.js";

const USAGE = "usage: node scripts/synth-trial/check.js <leg dir>";

/** @param {string} path */
const isDir = (path) => { try { return statSync(path).isDirectory(); } catch { return false; } };

/**
 * @param {string[]} argv @param {{ log?: string, out?: (line: string) => void, err?: (line: string) => void }} [io]
 * @returns {Promise<number>}
 */
export async function main(argv, io = {}) {
  const out = io.out ?? ((/** @type {string} */ l) => console.log(l));
  const err = io.err ?? ((/** @type {string} */ l) => console.error(l));
  const log = io.log ?? process.env.SYNTH_TRIAL_LOG;
  if (argv.length !== 1 || argv[0].startsWith("-")) { err(USAGE); return 2; }
  const dir = resolve(argv[0]);
  if (!isDir(dir)) { err(`${dir} is not a folder`); return 4; }
  /** @param {unknown} extra */
  const record = (extra) => { if (log) { try { appendFileSync(log, `${JSON.stringify({ at: new Date().toISOString(), ...(/** @type {object} */ (extra)) })}\n`); } catch { /* a log that cannot be written must not hide the result */ } } };
  try {
    const r = await checkLeg(dir);
    for (const v of r.violations) out(`${v.code} ${v.message}`);
    if (r.violations.length) out(`  (${[...new Set(r.violations.map((v) => v.code))].map((c) => `${c}: ${CODES[/** @type {keyof typeof CODES} */ (c)] ?? "?"}`).join("; ")})`);
    for (const g of r.gaps) out(`kit gap ${g.id} (not a failure; say in REPORT.md what you met): ${g.message}`);
    for (const n of r.notes) out(`note: ${n}`);
    out(`measured: ${JSON.stringify(r.measured)}`);
    out(r.violations.length ? `checked ${dir}: ${r.violations.length} violation${r.violations.length === 1 ? "" : "s"}` : `checked ${dir}: clean`);
    record({ clean: r.violations.length === 0, codes: r.violations.map((v) => v.code), violations: r.violations, gaps: r.gaps.map((g) => g.id), notes: r.notes, measured: r.measured });
    return r.violations.length ? 1 : 0;
  } catch (e) {
    err(`the checker failed: ${e instanceof Error ? e.message : String(e)}`);
    record({ failed: true, stack: e instanceof Error ? e.stack : String(e) });
    return 3;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) process.exitCode = await main(process.argv.slice(2));

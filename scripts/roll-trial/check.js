// The roll trial's checker, as a command:  node scripts/roll-trial/check.js <leg dir>
// The logic is in checker/; this file parses the arguments, prints, logs and sets the exit code. Every invocation is
// appended as one JSON line to the file named by ROLL_TRIAL_LOG, if set. The stack of a checker failure goes only to
// the log, so a blind leg sees no repository paths. Adapted from scripts/lens-trial/check.js.

import { appendFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { checkLeg, CheckTargetError } from "./checker/leg.js";

export const EXIT = Object.freeze({ ok: 0, violations: 1, usage: 2, crash: 3, target: 4 });

const PRIMER = `usage: check.sh            (checks your folder: the package folder, workbench.js and REPORT.md)

Loads your package as the workbench page does, builds its examples and runs its tests. Plays each example alone on the
page, then loads and plays workbench.js. Where a view is a pure render function, the kit's render check runs it: it
fails on a throw, a result that is not a string, markup that is not well formed, an enabled drag handle the markup
lacks, a gesture attribute naming what your package does not declare, or a render that is not pure. Then it sends each
example and the glue seeded interactions made from your declarations alone, at their ranges' edges too and some invalid
ones, and checks after each that nothing threw, the run reported no error, and every render still passes. The sequence
is the same on every run. A view that is a custom element is not run: the check says so, and what it draws is yours to
look at. It lays out no page and sees no pixels, and it does not judge what your piano roll does. Prints every problem
as
  <file>:<line>: <code> <message>
    fix: <what to do>
and notes with what it measured.
K… are kit/package's, U… and L… a UI lambda's, S… kit/compose's, H… kit/page's, N… kit/run's, W… kit/view's render check, LOAD the page host's, T… this trial's.
Exit 0: no violations. 1: violations. 2: bad invocation. 3: the checker itself failed. 4: the folder is missing.`;

/** @param {string[]} argv @returns {Promise<number>} */
export async function main(argv) {
  const log = process.env.ROLL_TRIAL_LOG;
  /** @type {Record<string, unknown>} */
  const entry = { time: new Date().toISOString(), dir: null, ok: false, problem: null, codes: [], diagnostics: [], measured: null };
  /** @param {number} code @param {string | null} [problem] */
  const finish = (code, problem = null) => {
    entry.problem = problem;
    if (log) try { appendFileSync(log, JSON.stringify(entry) + "\n"); } catch (e) { console.error(`warning: cannot write the log: ${/** @type {Error} */ (e).message}`); }
    return code;
  };
  if (argv.includes("--help") || argv.includes("-h")) { console.log(PRIMER); entry.ok = true; return finish(EXIT.ok); }
  if (argv.length !== 1 || argv[0].startsWith("-")) { console.error(PRIMER); return finish(EXIT.usage, `usage: ${argv.join(" ")}`); }
  const dir = argv[0];
  entry.dir = resolve(dir);
  try {
    const r = await checkLeg(dir);
    for (const d of r.diagnostics) console.log(`${join(dir, d.file)}:${d.line}: ${d.code}${d.severity === "warning" ? " (warning)" : ""} ${d.message}\n  fix: ${d.fix}`);
    for (const n of r.notes) console.log(`note: ${n}`);
    const errors = r.diagnostics.filter((d) => d.severity === "error").length;
    console.log(r.ok ? `${dir}: no violations` : `${dir}: ${errors} violation${errors === 1 ? "" : "s"}`);
    Object.assign(entry, { ok: r.ok, codes: r.diagnostics.filter((d) => d.severity === "error").map((d) => d.code), diagnostics: r.diagnostics, measured: r.measured });
    return finish(r.ok ? EXIT.ok : EXIT.violations);
  } catch (e) {
    const err = /** @type {Error} */ (e);
    if (e instanceof CheckTargetError) { console.error(`error: ${err.message}`); return finish(EXIT.target, err.message); }
    console.error(`error: the checker itself failed: ${err.message}`);
    return finish(EXIT.crash, `the checker failed: ${err.stack ?? err.message}`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) process.exitCode = await main(process.argv.slice(2));

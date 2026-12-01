// The Language Design Playground trial's checker, as a command:  node scripts/playground-trial/check.js <leg dir>
// The logic is in checker/; this file parses the arguments, prints, logs and sets the exit code. Every invocation is
// appended as one JSON line to the file named by PLAYGROUND_TRIAL_LOG, if set. The stack of a checker failure goes only
// to the log, so a blind leg sees no repository paths.

import { appendFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { checkLeg, CheckTargetError } from "./checker/leg.js";

export const EXIT = Object.freeze({ ok: 0, violations: 1, usage: 2, crash: 3, target: 4 });

const PRIMER = `usage: check.sh            (checks your folder: the package folder, workbench.js and REPORT.md)

Loads your package and workbench.js as the workbench page does, then plays them on the page's session: it sends texts
through your source and grammar text Controls, as the page does, and reads your value outputs and your views. It checks
a table of sources for their values and their parse error positions, sends grammars through the grammar Control and
checks that what parses follows them, that a grammar that is not one does not stop the part, that your views show the
tree, the result and a parse error's line and column, and that a pathological input comes back inside a time budget
(in a child process it stops when one hangs). Then it reads REPORT.md. Prints every problem as
  <file>:<line>: <code> <message>
    fix: <what to do>
K..., U..., L..., S... are the kit's, H..., N..., W... the page's and the run's, LOAD the host's, T... this trial's.
A T190 is a kit gap: one the kit may not let you meet. Name its id under Kit gaps in REPORT.md and it passes.
Exit 0: no violations. 1: violations. 2: bad invocation. 3: the checker itself failed. 4: the folder is missing.`;

/** @param {string[]} argv @returns {Promise<number>} */
export async function main(argv) {
  const log = process.env.PLAYGROUND_TRIAL_LOG;
  /** @type {Record<string, unknown>} */
  const entry = { time: new Date().toISOString(), dir: null, ok: false, problem: null, codes: [], diagnostics: [], notes: [] };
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
    Object.assign(entry, { ok: r.ok, codes: r.diagnostics.filter((d) => d.severity === "error").map((d) => d.code), diagnostics: r.diagnostics, notes: r.notes });
    return finish(r.ok ? EXIT.ok : EXIT.violations);
  } catch (e) {
    const err = /** @type {Error} */ (e);
    if (e instanceof CheckTargetError) { console.error(`error: ${err.message}`); return finish(EXIT.target, err.message); }
    console.error(`error: the checker itself failed: ${err.message}`);
    return finish(EXIT.crash, `the checker failed: ${err.stack ?? err.message}`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) process.exitCode = await main(process.argv.slice(2));

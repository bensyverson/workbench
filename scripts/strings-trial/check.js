// The strings trial's checker, as a command:  node scripts/strings-trial/check.js <p|g> <leg dir>
// The logic is in checker/; this file parses the arguments, prints, logs and sets the exit code. Every invocation is
// appended as one JSON line to the file named by STRINGS_TRIAL_LOG, if set. The stack of a checker failure goes only to
// the log, so a blind leg sees no repository paths.

import { appendFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { checkLeg, CheckTargetError } from "./checker/leg.js";
import { TASK_IDS } from "./checker/spec.js";

export const EXIT = Object.freeze({ ok: 0, violations: 1, usage: 2, crash: 3, target: 4 });

const PRIMER = `usage: check.sh            (checks your folder: the package folder, workbench.js and REPORT.md)

Loads your package and workbench.js as the workbench page does, plays them on the page's session by typing texts into
your text Control, and reads your value outputs (and, for the layout task, the state's words). It checks the answers
for ordinary, generated and held-out inputs, including empty input, a syntax error, a character above U+FFFF and deep
nesting, and that no text is read in trusted JavaScript (rule R1). Then it reads REPORT.md. Prints every problem as
  <file>:<line>: <code> <message>
    fix: <what to do>
K..., U..., L..., S... are the kit's, H..., N..., W... the page's and the run's, LOAD the host's, ST... this trial's.
A "note:" line is a finding about the kit, not a violation. Exit 0: no violations. 1: violations. 2: bad invocation.
3: the checker itself failed. 4: the folder is missing.`;

/** @param {string[]} argv @returns {Promise<number>} */
export async function main(argv) {
  const log = process.env.STRINGS_TRIAL_LOG;
  /** @type {Record<string, unknown>} */
  const entry = { time: new Date().toISOString(), task: null, dir: null, ok: false, problem: null, codes: [], diagnostics: [], notes: [] };
  /** @param {number} code @param {string | null} [problem] */
  const finish = (code, problem = null) => {
    entry.problem = problem;
    if (log) try { appendFileSync(log, JSON.stringify(entry) + "\n"); } catch (e) { console.error(`warning: cannot write the log: ${/** @type {Error} */ (e).message}`); }
    return code;
  };
  if (argv.includes("--help") || argv.includes("-h")) { console.log(PRIMER); entry.ok = true; return finish(EXIT.ok); }
  if (argv.length !== 2 || !TASK_IDS.includes(argv[0])) { console.error(PRIMER); return finish(EXIT.usage, `usage: ${argv.join(" ")}`); }
  const task = /** @type {"p" | "g"} */ (argv[0]);
  const dir = argv[1];
  entry.task = task;
  entry.dir = resolve(dir);
  try {
    const r = await checkLeg(dir, task);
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

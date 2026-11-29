// The workbench trial's checker, as a command:  node scripts/workbench-trial/check.js --form <glue | dialect> <leg dir>
// The logic is in checker/; this file parses the arguments, prints, logs and sets the exit code. Every invocation is
// appended as one JSON line to the file named by WORKBENCH_TRIAL_LOG, if set. The stack of a checker failure goes only
// to the log, so a blind leg sees no repository paths. Adapted from scripts/camera-trial/check.js.

import { appendFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { checkLeg, CheckTargetError } from "./checker/leg.js";
import { FORMS } from "./setup.js";

export const EXIT = Object.freeze({ ok: 0, violations: 1, usage: 2, crash: 3, target: 4 });

const PRIMER = `usage: check.sh            (checks your folder: workbench.js, the three packages and REPORT.md)

Checks that voice/, mixer/ and keys/ are as they were given, that workbench.js is your only code file and imports only
what it may; builds workbench.js with the three packages, as the workbench page does; checks the built workbench
against task.md (its parts, wires, Controls, clock, edge and layout); plays it for two seconds and turns each Control;
and looks for REPORT.md's sections. Prints every problem as
  <file>:<line>: <code> <message>
    fix: <what to do>
and a note with what the play measured. T… are this trial's codes; every other code is the kit's own, and your
documentation says what it means.
Exit 0: no violations. 1: violations. 2: bad invocation. 3: the checker itself failed. 4: the folder is missing.`;

/** @param {string[]} argv @returns {Promise<number>} */
export async function main(argv) {
  const log = process.env.WORKBENCH_TRIAL_LOG;
  /** @type {Record<string, unknown>} */
  const entry = { time: new Date().toISOString(), dir: null, form: null, ok: false, problem: null, codes: [], diagnostics: [], measured: null };
  /** @param {number} code @param {string | null} [problem] */
  const finish = (code, problem = null) => {
    entry.problem = problem;
    if (log) try { appendFileSync(log, JSON.stringify(entry) + "\n"); } catch (e) { console.error(`warning: cannot write the log: ${/** @type {Error} */ (e).message}`); }
    return code;
  };
  if (argv.includes("--help") || argv.includes("-h")) { console.log(PRIMER); entry.ok = true; return finish(EXIT.ok); }
  const at = argv.indexOf("--form");
  const form = /** @type {import("./setup.js").Form} */ (at >= 0 ? argv[at + 1] : "");
  const rest = at >= 0 ? argv.filter((_, i) => i !== at && i !== at + 1) : argv;
  if (!FORMS.includes(form) || rest.length !== 1 || rest[0].startsWith("-")) { console.error(PRIMER); return finish(EXIT.usage, `usage: ${argv.join(" ")}`); }
  const dir = rest[0];
  entry.dir = resolve(dir);
  entry.form = form;
  try {
    const r = await checkLeg(dir, form);
    for (const d of r.diagnostics) console.log(`${join(dir, d.file)}:${d.line}: ${d.code}${d.severity === "warning" ? " (warning)" : ""} ${d.message}${d.fix ? `\n  fix: ${d.fix}` : ""}`);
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

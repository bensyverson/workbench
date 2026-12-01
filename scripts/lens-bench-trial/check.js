// The Lens Bench Kit trial's checker, as a command:  node scripts/lens-bench-trial/check.js <leg dir>
// The logic is in checker/; this file parses the arguments, prints, logs and sets the exit code. Every invocation is
// appended as one JSON line to the file named by LENS_BENCH_LOG, if set. LENS_BENCH_FUZZ sets how many interactions
// the fuzzer sends each example and the glue (default 120; 0 skips it): the tests use it, a leg's check.sh does not.
// The stack of a checker failure goes only to the log, so a blind leg sees no repository paths.

import { appendFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { checkLeg, CheckTargetError, FUZZ } from "./checker/leg.js";
import { CODES } from "./checker/codes.js";

export const EXIT = Object.freeze({ ok: 0, violations: 1, usage: 2, crash: 3, target: 4 });

const PRIMER = `usage: check.sh            (checks your folder: the package folder and workbench.js)

Loads your package as the workbench page does, builds its examples and runs its tests. Plays the two prescribed
examples on the page: their efl and bfl against a paraxial trace of the published prescription; the cross-section view
(a Grip dragged in its frame, as a view's wb-grip events would); the performance view, which must draw an x/y chart as
an svg (enough points, axes, labels) that follows the lens; the sensor param set; each Control played. It scales every
number in your JSON data files in a copy of the package and expects the runtime's answer to move: the glass catalog
must be read from the data file. Then it loads workbench.js, reads its page tree (tabs holding two views, a split, a
Controls panel) and plays it. Every example and the glue are also sent seeded interactions made from your declarations,
and every view still has to pass the kit's render check after each. It runs no element and sees no pixels: whether the
picture is the lens is yours to judge. Prints every problem as
  <file>:<line>: <code> <message>
    fix: <what to do>
and a note per example with what it measured.
K… are kit/package's, U… and L… a UI lambda's (a view's read), S… and B… the workbench file's, H… kit/page's, N… kit/run's, W… kit/view's render check, LOAD the page host's, T2… this trial's.
Exit 0: no violations. 1: violations. 2: bad invocation. 3: the checker itself failed. 4: the folder is missing.

This trial's codes:
${Object.entries(CODES).map(([code, what]) => `  ${code} ${what}`).join("\n")}`;

/** @param {string[]} argv @returns {Promise<number>} */
export async function main(argv) {
  const log = process.env.LENS_BENCH_LOG;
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
  const fuzz = process.env.LENS_BENCH_FUZZ;
  const fuzzSteps = fuzz !== undefined && /^\d+$/.test(fuzz) ? Number(fuzz) : FUZZ.steps;
  try {
    const r = await checkLeg(dir, { fuzzSteps });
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

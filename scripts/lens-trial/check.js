// The Lens Bench trial's checker, as a command:  node scripts/lens-trial/check.js [--mode draw|view|render] <leg dir>
// The mode is draw unless given (the 2026-11-29 run's: a Draw stage); view is the view contract's leg (a declared view);
// render is the leg whose views are pure render functions (the render check and the generated fuzzer run them).
// The logic is in checker/; this file parses the arguments, prints, logs and sets the exit code. Every invocation is
// appended as one JSON line to the file named by LENS_TRIAL_LOG, if set. The stack of a checker failure goes only to
// the log, so a blind leg sees no repository paths.

import { appendFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { checkLeg, CheckTargetError, MODES } from "./checker/leg.js";

export const EXIT = Object.freeze({ ok: 0, violations: 1, usage: 2, crash: 3, target: 4 });

const VIEW_PRIMER = `usage: check.sh            (checks your folder: the package folder and workbench.js)

Loads your package as the workbench page does, builds its examples and runs its tests, and checks its picture is a
declared view (no stage, no Draw output). Plays the two prescribed examples on the page (their efl and bfl against a
paraxial trace; a view placed; each Grip dragged in its view's frame, as your element's wb-grip events would; the
Controls played), then loads and plays workbench.js. It runs no element: it compares what your view is handed (the
state, its reads, its Grips), so what the element draws is yours to look at. Prints every problem as
  <file>:<line>: <code> <message>
    fix: <what to do>
and a note per example with what it measured.
K… are kit/package's, U… and L… a UI lambda's (a view's read), S… kit/compose's, H… kit/page's, N… kit/run's, LOAD the page host's, T… this trial's.
Exit 0: no violations. 1: violations. 2: bad invocation. 3: the checker itself failed. 4: the folder is missing.`;

const RENDER_PRIMER = `usage: check.sh            (checks your folder: the package folder and workbench.js)

Loads your package as the workbench page does, builds its examples and runs its tests, and checks its picture is a
declared view whose module exports render (no stage, no Draw output, no custom element). Plays the two prescribed
examples on the page (their efl and bfl against a paraxial trace; a view placed; each Grip dragged in its view's
frame; the Controls played), then loads and plays workbench.js. It runs your views: it calls each view's render on the snapshots
of a run and fails on a throw, a result that is not a string, markup that is not well formed, an enabled Grip with no
handle, a gesture attribute naming what your package does not declare, and a render that is not pure. Then it sends
each example and the glue seeded interactions made from your declarations (every Control, param and Grip, at their
ranges' edges too, and some invalid ones) and checks after each that nothing threw, the run reported no error, and
every render still passes. It lays out no page and sees no pixels: how the picture looks is yours to judge. Prints
every problem as
  <file>:<line>: <code> <message>
    fix: <what to do>
and a note per example with what it measured.
K… are kit/package's, U… and L… a UI lambda's (a view's read), S… kit/compose's, H… kit/page's, N… kit/run's, W… kit/view's render check, LOAD the page host's, T… this trial's.
Exit 0: no violations. 1: violations. 2: bad invocation. 3: the checker itself failed. 4: the folder is missing.`;

const PRIMER = `usage: check.sh            (checks your folder: the package folder and workbench.js)

Loads your package as the workbench page does, builds its examples and runs its tests, plays the two prescribed
examples on the page (their efl and bfl against a paraxial trace, the Grips dragged, the Controls played), then loads
and plays workbench.js. Prints every problem as
  <file>:<line>: <code> <message>
    fix: <what to do>
and a note per example with what it measured.
K… are kit/package's, S… kit/compose's, H… kit/page's, N… kit/run's, J… kit/draw's, LOAD the page host's, T… this trial's.
Exit 0: no violations. 1: violations. 2: bad invocation. 3: the checker itself failed. 4: the folder is missing.`;

/** @param {string[]} argv @returns {Promise<number>} */
export async function main(argv) {
  const log = process.env.LENS_TRIAL_LOG;
  /** @type {Record<string, unknown>} */
  const entry = { time: new Date().toISOString(), dir: null, mode: null, ok: false, problem: null, codes: [], diagnostics: [], measured: null };
  /** @param {number} code @param {string | null} [problem] */
  const finish = (code, problem = null) => {
    entry.problem = problem;
    if (log) try { appendFileSync(log, JSON.stringify(entry) + "\n"); } catch (e) { console.error(`warning: cannot write the log: ${/** @type {Error} */ (e).message}`); }
    return code;
  };
  const given = argv;
  /** @type {import("./checker/leg.js").Mode} */
  let mode = "draw";
  if (argv[0] === "--mode") {
    const named = MODES.find((m) => m === argv[1]);
    if (!named) { console.error(`error: --mode takes one of ${MODES.join(", ")}\n\n${PRIMER}`); return finish(EXIT.usage, `usage: ${given.join(" ")}`); }
    mode = named;
    argv = argv.slice(2);
  }
  entry.mode = mode;
  const primer = mode === "render" ? RENDER_PRIMER : mode === "view" ? VIEW_PRIMER : PRIMER;
  if (argv.includes("--help") || argv.includes("-h")) { console.log(primer); entry.ok = true; return finish(EXIT.ok); }
  if (argv.length !== 1 || argv[0].startsWith("-")) { console.error(primer); return finish(EXIT.usage, `usage: ${given.join(" ")}`); }
  const dir = argv[0];
  entry.dir = resolve(dir);
  try {
    const r = await checkLeg(dir, { mode });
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

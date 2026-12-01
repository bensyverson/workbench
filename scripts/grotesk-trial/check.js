// The Grotesk trial's checker, as a command:  node scripts/grotesk-trial/check.js <leg dir>
// The logic is in checker/; this file parses the arguments, prints, logs and sets the exit code. Every invocation is
// appended as one JSON line to the file named by GROTESK_TRIAL_LOG, if set. The stack of a checker failure goes only to
// the log, so a blind leg sees no repository paths.

import { appendFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { checkLeg, CheckTargetError } from "./checker/leg.js";
import { CODES } from "./checker/codes.js";

export const EXIT = Object.freeze({ ok: 0, violations: 1, usage: 2, crash: 3, target: 4 });

const PRIMER = `usage: check.sh            (checks your folder: workbench.js, one package folder and REPORT.md)

Loads your workbench as the workbench page does, then does to it what a person would. It types a word into a text
Control and compares what your views draw; drags each Grip in its view as your view's wb-grip events would and checks
the Program's text changed by one number literal and the outlines followed; asks your package's file action for its
file, as the host would, and reads it with a plist reader of its own (at least six glyphs, each with a closed path);
changes the stem width literal in workbench.js and checks the exported coordinates follow in at least two glyphs.
It runs no element and sees no pixels: how the font looks is yours to look at.
Prints every problem as
  <file>:<line>: <code> <message>
    fix: <what to do>
G… are this trial's, and fail the run. KG… are kit gaps: something the task asks for that today's kit cannot do or
rules out. They never fail the run; list the ones you meet under "Kit gaps" in REPORT.md. K… B… D… L… S… U… W… H… N…
are the kit's own.
Exit 0: no violations. 1: violations. 2: bad invocation. 3: the checker itself failed. 4: the folder is missing.`;

/** @param {string[]} argv @returns {Promise<number>} */
export async function main(argv) {
  const log = process.env.GROTESK_TRIAL_LOG;
  /** @type {Record<string, unknown>} */
  const entry = { time: new Date().toISOString(), dir: null, ok: false, problem: null, codes: [], gaps: [], violations: [], measured: null };
  /** @param {number} code @param {string | null} [problem] */
  const finish = (code, problem = null) => {
    entry.problem = problem;
    if (log) try { appendFileSync(log, JSON.stringify(entry) + "\n"); } catch (e) { console.error(`warning: cannot write the log: ${/** @type {Error} */ (e).message}`); }
    return code;
  };
  if (argv.includes("--help") || argv.includes("-h")) { console.log(PRIMER); return EXIT.ok; }
  if (argv.length !== 1 || argv[0].startsWith("-")) { console.error(PRIMER); return finish(EXIT.usage, "bad invocation"); }
  const dir = resolve(argv[0]);
  entry.dir = dir;
  let r;
  try { r = await checkLeg(dir); } catch (e) {
    if (e instanceof CheckTargetError) { console.error(`error: ${e.message}`); return finish(EXIT.target, e.message); }
    entry.stack = e instanceof Error ? e.stack : String(e);
    console.error("error: the checker failed; this is a fault in the checker, not in your hand-in. Say so in your report.");
    return finish(EXIT.crash, e instanceof Error ? e.message : String(e));
  }
  for (const v of r.violations) {
    console.log(`${v.file ? `${v.file}${v.line ? `:${v.line}` : ""}: ` : ""}${v.code} ${v.message}`);
    const fix = CODES[v.code]?.fix;
    if (fix && !/\n {2}fix:/.test(v.message)) console.log(`  fix: ${fix}`);
  }
  for (const g of r.gaps) console.log(`kit gap ${g.code}: ${g.message}`);
  for (const n of r.notes) console.log(`note: ${n}`);
  for (const g of r.reported) console.log(`you reported: ${g}`);
  const m = r.measured;
  console.log(`note: ${m.glyphs ?? 0} glyphs exported, ${m.grips ?? 0} Grips, ${m.textControls ?? 0} text Controls, ${m.tableRows ?? 0} metrics rows${m.stemMutation ? `, a stem change moved ${/** @type {any} */ (m.stemMutation).changed.length} glyphs` : ""}`);
  console.log(`checked ${argv[0]}: ${r.violations.length} violation${r.violations.length === 1 ? "" : "s"}, ${r.gaps.length} kit gap${r.gaps.length === 1 ? "" : "s"}`);
  Object.assign(entry, { ok: r.violations.length === 0, codes: [...new Set(r.violations.map((v) => v.code))], gaps: r.gaps.map((g) => g.code), violations: r.violations, measured: r.measured });
  return finish(r.violations.length ? EXIT.violations : EXIT.ok);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) process.exitCode = await main(process.argv.slice(2));

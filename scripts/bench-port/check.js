// Checks a leg of the Bench port trial.
// Usage: node scripts/bench-port/check.js <lens|scene|synth|grotesk> <dir> [<entry> …]
// Exit 0 clean, 1 something fails, 2 bad invocation, 3 the checker failed, 4 the folder is missing.
// BENCH_PORT_LOG=<file> appends one JSON line per run; BENCH_PORT_SCALE=<0..1> runs that fraction of the inputs;
// BENCH_PORT_TIMING=0 leaves out the timing of passing entries (checker/timing.js).
import { appendFileSync, existsSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { checkLeg, TASK } from "./checker/leg.js";
import { format, summary } from "./checker/format.js";
import { TASKS } from "./checker/spec.js";

const [task, folder, ...only] = process.argv.slice(2);
const usage = () => { console.error(`usage: check.js <${TASKS.join("|")}> <dir> [<entry> …]`); process.exit(2); };
if (!TASKS.includes(/** @type {any} */ (task)) || !folder) usage();
const name = /** @type {import("./checker/spec.js").Task} */ (task);
const unknown = only.filter((n) => !Object.hasOwn(TASK[name].entries, n));
if (unknown.length) { console.error(`check.js: no entry ${unknown.join(", ")}; the entries are ${Object.keys(TASK[name].entries).join(", ")}`); process.exit(2); }
const dir = resolve(folder);
if (!existsSync(dir) || !statSync(dir).isDirectory()) { console.error(`check.js: no folder ${dir}`); process.exit(4); }
const scale = process.env.BENCH_PORT_SCALE === undefined ? undefined : Number(process.env.BENCH_PORT_SCALE);
if (scale !== undefined && !(scale > 0 && scale <= 1)) { console.error("check.js: BENCH_PORT_SCALE is above 0 and at most 1"); process.exit(2); }

/** @param {import("./checker/leg.js").Judged | null} j */
const timeOf = (j) => (j?.timing ? { original: j.timing.original, emitted: j.timing.emitted, ratio: j.timing.ratio } : undefined);

try {
  const started = Date.now();
  const result = await checkLeg(name, dir, { only, scale, timing: process.env.BENCH_PORT_TIMING !== "0" });
  console.log(format(result));
  const s = summary(result);
  if (process.env.BENCH_PORT_LOG) {
    appendFileSync(process.env.BENCH_PORT_LOG, `${JSON.stringify({ at: new Date().toISOString(), task, only, scale: scale ?? 1, ms: Date.now() - started, ...s, entries: Object.fromEntries(result.entries.map((e) => [e.name, { status: e.declared.status, tier: e.declared.tier, proposed: e.proposed?.status, codes: [...new Set(e.declared.found.map((d) => d.code))], time: timeOf(e.declared.status === "pass" ? e.declared : e.proposed) }])), problems: result.problems.map((p) => p.code), together: result.together?.map((d) => d.code) ?? null, report: result.report })}\n`);
  }
  process.exit(s.clean ? 0 : 1);
} catch (e) {
  console.error(`check.js: the checker failed: ${/** @type {Error} */ (e).stack}`);
  process.exit(3);
}

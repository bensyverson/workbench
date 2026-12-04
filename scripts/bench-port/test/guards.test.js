// What the checker must not be fooled by: a Kernel the IR verifier refuses, a proposals.js that reaches into the
// checker, a scaled run read as a full one, and an input that never varies.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { checkLeg, TASK } from "../checker/leg.js";
import { format, summary } from "../checker/format.js";
import { random } from "../checker/random.js";
import { readBench } from "../checker/source.js";
import { lowerEntry, unverified } from "../checker/lower.js";

const HERE = new URL("../", import.meta.url).pathname;

/** @param {Record<string, string>} files */
function leg(files) {
  const dir = mkdtempSync(join(tmpdir(), "bench-port-guard-"));
  mkdirSync(join(dir, "bench"));
  for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, name), text);
  return dir;
}

/** check.js run as a leg runs it: without the test suite's own verifier switch. @param {string[]} args @param {Record<string, string>} [env] */
const cli = (args, env = {}) => spawnSync(process.execPath, [join(HERE, "check.js"), ...args], { encoding: "utf8", env: { ...process.env, NODE_OPTIONS: "", BENCH_PORT_TIMING: "0", ...env } });

// The kit bugs that made such Kernels are fixed, so one is made here: a lowered Kernel with a type left unsettled.
test("a Kernel the IR verifier refuses is reported at the leg's function", () => {
  const units = readBench(join(HERE, "fixtures", "lens-ref")).units;
  const lowered = lowerEntry("atPlane", /** @type {any} */ (TASK.lens.entries.atPlane), units, "bench");
  assert.deepEqual(lowered.unverified, []);
  const kernel = { .../** @type {any} */ (lowered.kernel), returns: "unknown" };
  const found = unverified(/** @type {any} */ ({ results: [{ kernel }], helpers: [] }), ["atPlane"], new Map(units.map((u) => [u.name, u])));
  assert.ok(found.length > 0);
  assert.match(found[0].message, /^atPlane: /);
  assert.match(found[0].where, /\.js:\d+/);
});

const WRONG_PLANE = "export const atPlane = (ray, zPlane) => { const t = (zPlane - ray.z) / ray.dz; return [ray.x + t * ray.dx, ray.y + t * ray.dy + 1]; };\n";
const PLANE_PROPOSAL = "export default { atPlane: { why: \"the same\", params: [[\"x\", \"f64\"]], returns: \"f64\" } };\n";

test("a proposals.js that patches Math cannot turn a wrong declared entry into a pass", async () => {
  const dir = leg({ "bench/a.js": WRONG_PLANE, "proposals.js": `Math.max = () => Infinity;\n${PLANE_PROPOSAL}` });
  const r = await checkLeg("lens", dir, { only: ["atPlane"], scale: 0.1 });
  assert.equal(r.entries[0].declared.status, "wrong", format(r));
  assert.notEqual(r.entries[0].proposed?.status, undefined);
  assert.equal(Math.max(1, 2), 2, "the checker's own Math is untouched");
});

test("a proposals.js that exits cannot end the checker clean", async () => {
  const dir = leg({ "bench/a.js": WRONG_PLANE, "proposals.js": `process.exit(0);\n${PLANE_PROPOSAL}` });
  const r = cli(["lens", dir, "atPlane"], { BENCH_PORT_SCALE: "0.1" });
  assert.equal(r.status, 1, r.stdout + r.stderr);
  assert.match(r.stdout, /BP120 proposals\.js: [\s\S]*atPlane \[first\] {2}WRONG/);
  const lib = await checkLeg("lens", dir, { only: ["atPlane"], scale: 0.1 });
  assert.equal(summary(lib).clean, false);
});

test("an adapter that exits cannot end the checker clean either", () => {
  const dir = leg({ "bench/a.js": "export const atPlane = (x) => x;\n", "proposals.js": "export default { atPlane: { why: \"x\", params: [[\"x\", \"f64\"]], returns: \"f64\", args: () => process.exit(0) } };\n" });
  const r = cli(["lens", dir, "atPlane"], { BENCH_PORT_SCALE: "0.1" });
  assert.equal(r.status, 1, r.stdout + r.stderr);
  assert.match(r.stdout, /BP120 proposals\.js: /);
});

test("the log line says what fraction of the inputs ran", () => {
  const dir = leg({ "bench/a.js": "export const sag = (r, y) => r + y;\n" });
  const log = join(dir, "log.jsonl");
  cli(["lens", dir, "sag"], { BENCH_PORT_LOG: log, BENCH_PORT_SCALE: "0.1" });
  cli(["lens", dir, "sag"], { BENCH_PORT_LOG: log });
  assert.deepEqual(readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l).scale), [0.1, 1]);
});

test("setup's inputs give stop openings other than zero, and some to a lens it does not open", () => {
  const entry = TASK.lens.spec.setup;
  const r = random(5);
  let kept = 0;
  for (let i = 0; i < entry.n; i++) {
    const args = entry.cases(r, i);
    const given = /** @type {any} */ (args[0]).rs;
    const out = /** @type {any} */ (entry.oracle(...structuredClone(args)));
    if (!out.ok && given !== 0 && out.rs === given) kept++;
  }
  assert.ok(kept > 0, "no not-ok lens carries a stop opening of its own");
});

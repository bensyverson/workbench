// The checker's timing: the emitted JavaScript against the original, as information beside a passing entry.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { median, timeEntry, probeLimit } from "../checker/timing.js";
import { checkLeg, TASK } from "../checker/leg.js";
import { random } from "../checker/random.js";
import { format, summary } from "../checker/format.js";

const HERE = new URL("../", import.meta.url).pathname;
const QUICK = { repeats: 3, warmMs: 1, sampleMs: 0.5 };

const SAG = "export const sag = (r, y) => (r === 0 ? 0 : r - Math.sign(r) * Math.sqrt(Math.max(0, r * r - y * y)));\n";

/** @param {string} text */
function leg(text) {
  const dir = mkdtempSync(join(tmpdir(), "bench-port-time-"));
  mkdirSync(join(dir, "bench"));
  writeFileSync(join(dir, "bench", "a.js"), text);
  return dir;
}

test("a median is the middle value, or the mean of the middle two", () => {
  assert.equal(median([5, 1, 9]), 5);
  assert.equal(median([4, 1, 3, 2]), 2.5);
});

test("an entry is timed on the same inputs on both sides, per call, over several repeats", () => {
  const seen = { original: new Set(), emitted: new Set() };
  const entry = { n: 4, cases: (/** @type {any} */ r) => [r.int(0, 1000000)], oracle: (/** @type {number} */ x) => { seen.original.add(x); return x; } };
  const t = timeEntry("f", entry, (/** @type {number} */ x) => { seen.emitted.add(x); return x; }, QUICK);
  assert.deepEqual([...seen.original], [...seen.emitted]);
  assert.equal(t.inputs, 4);
  assert.equal(t.repeats, 3);
  assert.ok(Number(t.original) > 0 && Number(t.emitted) > 0);
  assert.equal(t.ratio, Number(t.emitted) / Number(t.original));
  assert.equal(t.failed, null);
});

test("an entry may declare its timing inputs and the function to time against", () => {
  let asked = 0;
  const entry = { n: 4, cases: () => [1], oracle: () => assert.fail("the declared original is timed, not the oracle"), timing: { label: "a long one", cases: () => [[7], [8]], original: (/** @type {number} */ x) => { asked += x; return x; } } };
  const t = timeEntry("f", entry, (/** @type {number} */ x) => x, QUICK);
  assert.deepEqual([t.inputs, t.label], [2, "a long one"]);
  assert.ok(asked > 0);
});

test("an entry with nothing to time against is timed alone", () => {
  const t = timeEntry("f", { n: 2, cases: () => [1], oracle: () => 1, timing: { original: null } }, () => 1, QUICK);
  assert.equal(t.original, null);
  assert.equal(t.ratio, null);
  assert.ok(t.emitted !== null && t.emitted > 0);
});

test("an original that changes its arguments is given fresh ones for every call", () => {
  let dirty = 0;
  const entry = { n: 3, cases: () => [{ hits: 0 }], oracle: (/** @type {{ hits: number }} */ o) => { if (o.hits++) dirty++; }, timing: { fresh: true } };
  const t = timeEntry("f", entry, (/** @type {{ hits: number }} */ o) => o.hits, QUICK);
  assert.equal(dirty, 0);
  assert.equal(t.failed, null);
});

test("a proposal's adapter shapes the emitted side's inputs outside the timed calls", () => {
  const got = new Set();
  let adapted = 0;
  const entry = { n: 2, cases: () => [3], oracle: (/** @type {number} */ x) => x };
  timeEntry("f", entry, (/** @type {number} */ x) => { got.add(x); return x; }, { ...QUICK, args: (/** @type {number} */ x) => { adapted++; return [x * 2]; } });
  assert.deepEqual([...got], [6]);
  assert.equal(adapted, 2);
});

test("a timing input that throws is reported, never thrown", () => {
  const t = timeEntry("f", { n: 1, cases: () => [1], oracle: (/** @type {number} */ x) => x }, () => { throw new Error("out of steps"); }, QUICK);
  assert.match(String(t.failed), /out of steps/);
});

test("a real-size probe says whether the input fits the budgets, and how long each side took", () => {
  const entry = { n: 1, cases: () => [1], oracle: (/** @type {number} */ x) => x, limit: { label: "the largest", args: () => [5] } };
  const fits = probeLimit(entry, (/** @type {number} */ x) => x);
  assert.deepEqual([fits?.label, fits?.failed], ["the largest", null]);
  assert.ok(fits && fits.emitted !== null && fits.original !== null);
  const over = probeLimit(entry, () => { throw new Error("steps ran out"); });
  assert.match(String(over?.failed), /steps ran out/);
  assert.equal(probeLimit({ n: 1, cases: () => [], oracle: () => 0 }, () => 0), null);
});

test("a passing entry is timed when asked, and the report gives both times and their ratio", async () => {
  const dir = leg(SAG);
  const r = await checkLeg("lens", dir, { only: ["sag"], scale: 0.1, timing: QUICK });
  const d = /** @type {any} */ (r.entries[0].declared);
  assert.equal(d.status, "pass");
  assert.ok(d.timing.original > 0 && d.timing.emitted > 0 && d.timing.ratio > 0);
  assert.match(format(r), /time \(median of 3 after warm-up, over \d+ inputs\): original [\d.e-]+ ms, emitted JavaScript [\d.e-]+ ms a call, [\d.]+x the original/);
  const untimed = await checkLeg("lens", dir, { only: ["sag"], scale: 0.1 });
  assert.equal(/** @type {any} */ (untimed.entries[0].declared).timing, null);
  assert.deepEqual(summary(untimed), summary(r), "timing never changes the score");
});

test("an entry that fails is not timed", async () => {
  const r = await checkLeg("lens", leg("export const sag = (r, y) => r + y;\n"), { only: ["sag"], scale: 0.1, timing: QUICK });
  assert.equal(/** @type {any} */ (r.entries[0].declared).timing, null);
});

test("check.js times a passing entry, and BENCH_PORT_TIMING=0 turns it off", () => {
  const dir = leg(SAG);
  const run = (/** @type {Record<string, string>} */ env) => spawnSync(process.execPath, [join(HERE, "check.js"), "lens", dir, "sag"], { encoding: "utf8", env: { ...process.env, BENCH_PORT_SCALE: "0.1", ...env } }).stdout;
  assert.match(run({}), /emitted JavaScript [\d.e-]+ ms/);
  assert.doesNotMatch(run({ BENCH_PORT_TIMING: "0" }), /emitted JavaScript [\d.e-]+ ms/);
});

test("an oracle that remembers the original's answers is never what is timed", () => {
  const { pixelLevels, photograph } = TASK.scene.spec;
  assert.equal(pixelLevels.timing?.original, null, "the original draws no single pixel");
  const args = photograph.cases(random(1), 0);
  const original = /** @type {(...a: any[]) => unknown} */ (photograph.timing?.original);
  assert.deepEqual(original(...args), photograph.oracle(...args));
  assert.notEqual(original(...args), original(...args), "each call draws the picture again");
});

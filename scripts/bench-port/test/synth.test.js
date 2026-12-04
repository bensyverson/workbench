// The synth task: signatures as the original takes and returns them, entries with no declared signature, and the
// reference on the entries that prove the harness can be passed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { checkLeg, TASK } from "../checker/leg.js";
import { format, summary } from "../checker/format.js";
import { random } from "../checker/random.js";

const REF = new URL("../fixtures/synth-ref/", import.meta.url).pathname;
const OPEN = ["release", "stepEnv", "patchOfRecord", "exportWav"];

/** @param {Record<string, string>} files */
function leg(files) {
  const dir = mkdtempSync(join(tmpdir(), "bench-port-synth-"));
  for (const [name, text] of Object.entries(files)) { mkdirSync(dirname(join(dir, name)), { recursive: true }); writeFileSync(join(dir, name), text); }
  return dir;
}

test("the entries that kit types cannot say have no declared signature, and say why", () => {
  const { entries } = TASK.synth;
  assert.deepEqual(Object.keys(entries).filter((n) => "open" in entries[n]), OPEN);
  for (const name of OPEN) {
    const e = /** @type {any} */ (entries[name]);
    assert.ok(e.open.length > 20 && e.note.length > 20, name);
    assert.equal(e.params, undefined);
    assert.equal(e.returns, undefined);
  }
});

test("each synth entry's inputs are ones the original takes, the same on every run", () => {
  for (const [name, entry] of Object.entries(TASK.synth.spec)) {
    const a = entry.cases(random(3), 0), b = entry.cases(random(3), 0);
    assert.deepEqual(a, b, name);
    assert.notEqual(entry.oracle(...structuredClone(a)), undefined, name);
  }
});

test("renderPatch's inputs reach voice stealing, clipping, bit crush, a cycle and voices that die", () => {
  const entry = TASK.synth.spec.renderPatch;
  const r = random(11);
  const seen = { stolen: 0, clipped: 0, crushed: 0, cycle: 0, sounding: 0 };
  for (let i = 0; i < entry.n; i++) {
    const [patch, notes, frames] = entry.cases(r, i);
    const out = /** @type {any} */ (entry.oracle(...structuredClone([patch, notes, frames])));
    assert.equal(out.samples.length, frames);
    const sr = patch.settings.sampleRate;
    const at = notes.filter((/** @type {any} */ n) => Math.round(n.start * sr) < frames);
    if (at.some((/** @type {any} */ n) => at.filter((/** @type {any} */ m) => m.start <= n.start && m.start + m.duration > n.start).length > patch.settings.voices)) seen.stolen++;
    if (out.clipped > 0) seen.clipped++;
    if (patch.settings.bits < 24) seen.crushed++;
    if (out.peak === 0 && notes.length > 0) seen.cycle++;
    if (out.peak > 0) seen.sounding++;
  }
  for (const [what, n] of Object.entries(seen)) assert.ok(n > 0, `no input reaches: ${what}`);
});

test("an entry with no declared signature waits for a proposal, and never counts as a declared pass", async () => {
  const dir = leg({ "bench/a.js": "export const release = (e) => ({ level: e.level, stage: \"release\", spec: e.spec, a: e.a, d: e.d, r: e.r });\n" });
  const r = await checkLeg("synth", dir, { only: ["release"], scale: 0.1 });
  assert.equal(r.entries[0].declared.status, "open");
  assert.equal(r.entries[0].proposed, null);
  assert.match(format(r), /release \[first\] {2}NO DECLARED SIGNATURE[\s\S]*propose one in proposals\.js/);
  const s = summary(r);
  assert.deepEqual([s.total, s.pass, s.open, s.clean], [0, 0, { pass: 0, total: 1 }, false]);
});

test("an entry with no declared signature passes under a proposal, counted apart", async () => {
  const dir = leg({
    "bench/a.js": "export const released = (e) => ({ level: e.level, stage: \"release\", spec: e.spec, a: e.a, d: e.d, r: e.r });\n",
    "proposals.js": [
      "import { struct, enumOf } from \"kit/define\";",
      "const SPEC = struct({ name: \"str\", attack: \"f64\", decay: \"f64\", sustain: \"f64\", release: \"f64\" }, { optional: [\"name\"] });",
      "const ENV = struct({ level: \"f64\", stage: enumOf([\"attack\", \"decay\", \"release\"]), spec: SPEC, a: \"f64\", d: \"f64\", r: \"f64\" });",
      "export default { release: { why: \"it returns the envelope\", calls: \"released\", params: [[\"e\", ENV]], returns: ENV } };",
    ].join("\n"),
  });
  const r = await checkLeg("synth", dir, { only: ["release"], scale: 0.1, timing: { repeats: 3, warmMs: 1, sampleMs: 0.5 } });
  assert.equal(r.entries[0].declared.status, "open");
  assert.equal(r.entries[0].proposed?.status, "pass", format(r));
  assert.ok(Number(/** @type {any} */ (r.entries[0].proposed).timing.ratio) > 0);
  const s = summary(r);
  assert.deepEqual([s.total, s.pass, s.proposed, s.open], [0, 0, 0, { pass: 1, total: 1 }]);
  assert.match(format(r), /1 entry has no declared signature, and 1 passes under a proposal/);
});

test("the synth reference passes the render and envelope entries", async () => {
  const only = ["makeEnv", "release", "stepEnv", "shape", "renderPatch"];
  const r = await checkLeg("synth", REF, { only, scale: 0.15 });
  assert.deepEqual(r.problems, []);
  const status = Object.fromEntries(r.entries.map((e) => [e.name, "open" === e.declared.status ? e.proposed?.status : e.declared.status]));
  assert.deepEqual(status, Object.fromEntries(only.map((n) => [n, "pass"])), format(r));
  const render = /** @type {any} */ (r.entries.find((e) => e.name === "renderPatch")).declared;
  assert.equal(render.tier, "cpu");
  assert.match(render.needs.join("; "), /loop \(order .*bench\/graph\.js:\d+\)/);
  assert.equal(render.outcome.apart, 0);
  assert.ok(render.outcome.steps > 0);
});

// Restarts and the run's place between instants: a rebuild that restarts a stopped part (or fixes a failed init)
// takes effect at its own stamp, whatever other parts make instants (ruling R2), gives the same run however runUntil
// is chunked, and no instant runs ahead of an input already applied; a replay applies the inputs a run applied after
// its last instant; a stopped part takes no Events (Ben, 2026-11-26): records sent to it are dropped and counted,
// noted once per wire per stop (R3), and a restart begins with empty queues.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { bursts, rightAt, tiny, pair, ticker, composedFrom } from "./helpers.js";

/** One tick part (1/4 s) whose step throws once k reaches 3: it stops at T = 3/4, and then no part is due. */
function lonely() {
  const t = tiny("tk", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ k: 0 }), step: (/** @type {any} */ s) => { if (s.k >= 3) throw new Error("boom"); return { k: s.k + 1 }; } });
  const runtimes = [t.runtime];
  const composed = composedFrom(workbench("c").part(/** @type {any} */ (t.grammar("tk"))).show("state"));
  // at T = 2 the host swaps the package (the same record, a new package key): init reruns, and the part restarts
  const restart = { kind: "rebuild", T: 2, part: "tk", record: composed.parts[0].record, package: { content: "sha256-B" } };
  const opts = { runtimes, packages: [{ name: "tk", content: "sha256-A" }], dev: false };
  return { composed, runtimes, restart, opts };
}

/** @param {any} r */
const sig = (r) => JSON.stringify({ hashes: r.hashes, builds: r.builds });

test("a restart while no part is due: one go, any chunking and a live input give the same instants, counted from the stamp", () => {
  const { composed, restart, opts } = lonely();
  const oneGo = createRun(composed, { ...opts, inputs: [restart] });
  oneGo.runUntil(3);
  // the restarted part's clock counts from the rebuild's stamp: its first instant is the first multiple at or after 2
  assert.deepEqual(oneGo.hashes.map((h) => h.T), ["0", "1/4", "1/2", "3/4", "2", "9/4", "5/2", "11/4"]);
  assert.deepEqual(oneGo.builds[0].boundary, { after: "3/4", before: "2" });
  assert.equal(oneGo.snapshot("tk").revision, 2);
  for (const cuts of [[2, 3], [1, 2, 2.1, 3], [2.5, 3], [1.999, 2.001, 3], [0.75, 3]]) {
    const chunked = createRun(composed, { ...opts, inputs: [restart] });
    for (const t of cuts) chunked.runUntil(t);
    assert.equal(sig(chunked), sig(oneGo), `cuts ${cuts}`);
  }
  // the host adds the rebuild live, while the run stands at 2
  const live = createRun(composed, opts);
  live.runUntil(2);
  live.input({ ...restart });
  live.runUntil(3);
  assert.equal(sig(live), sig(oneGo));
  const rp = replay(composed, { runtimes: opts.runtimes, packages: opts.packages, dev: false }, live.record());
  assert.deepEqual(rp.diagnostics, []);
});

test("a fixed init while every other part is demand: the restarted part's instants start at the rebuild's stamp in any chunking", () => {
  let broken = true;
  const t = tiny("tk", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 4 }), init: () => { if (broken) throw new Error("bad init"); return { k: 0 }; }, step: (/** @type {any} */ s) => ({ k: s.k + 1 }) });
  const d = tiny("dm", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } }, { clock: () => ({ demand: true }), init: () => ({ k: 0 }), step: (/** @type {any} */ s) => ({ k: s.k + 1 }) });
  const runtimes = [t.runtime, d.runtime];
  const composed = composedFrom(workbench("c").part(/** @type {any} */ (t.grammar("tk"))).part(/** @type {any} */ (d.grammar("dm"))).show("state"));
  const fix = { kind: "rebuild", T: 1.1, part: "tk", record: composed.parts[0].record, package: { content: "sha256-B" } };
  const opts = { runtimes, packages: [{ name: "tk", content: "sha256-A" }], dev: false };
  broken = true;
  const first = createRun(composed, { ...opts, inputs: [fix] });
  assert.equal(first.state("tk"), null);
  broken = false;
  first.runUntil(2);
  assert.deepEqual(first.hashes.map((h) => h.T), ["0", "5/4", "3/2", "7/4", "2"]);
  assert.equal(first.state("tk").k, 4);
  for (const cuts of [[1, 2], [1.1, 1.2, 2], [1.5, 2]]) {
    broken = true;
    const chunked = createRun(composed, { ...opts, inputs: [fix] });
    broken = false;
    for (const c of cuts) chunked.runUntil(c);
    assert.equal(sig(chunked), sig(first), `cuts ${cuts}`);
  }
});

test("step() applies the inputs stamped while no part is due, and runs the restarted part's first instant", () => {
  const { composed, restart, opts } = lonely();
  const run = createRun(composed, { ...opts, inputs: [restart] });
  for (let i = 0; i < 4; i++) run.step();
  assert.equal(run.step()?.T, "2");
  assert.equal(run.snapshot("tk").revision, 2);
});

test("replay applies the inputs a run applied after its last instant: a rebuild in runUntil's tail replays clean", () => {
  const { composed, runtimes } = bursts();
  const same = structuredClone(composed.parts[0].record);
  const packages = [{ name: "maze", content: "sha256-A" }];
  const run = createRun(composed, { runtimes, packages, inputs: [rightAt(0)] });
  run.runUntil(1.04);
  run.input({ kind: "rebuild", T: 1.045, part: "level", record: same, package: { content: "sha256-B" } });
  run.runUntil(1.05);
  assert.equal(run.builds.length, 1);
  assert.equal(run.record().T, "21/20");
  const r = replay(composed, { runtimes, packages }, run.record());
  assert.deepEqual(r.diagnostics, []);
  assert.equal(r.run.builds.length, 1);
  // and the run goes on from there as the replay does
  run.runUntil(2);
  const r2 = replay(composed, { runtimes, packages }, run.record());
  assert.deepEqual(r2.diagnostics, []);
});

test("an input stamped at or before the run's T applies at once, as runUntil(T) would, and a replay agrees", () => {
  const { composed, runtimes } = bursts();
  const same = structuredClone(composed.parts[0].record);
  const packages = [{ name: "maze", content: "sha256-A" }];
  const run = createRun(composed, { runtimes, packages, inputs: [rightAt(0)] });
  run.runUntil(1.05);
  run.input({ kind: "rebuild", T: 1.045, part: "level", record: same, package: { content: "sha256-B" } });
  assert.equal(run.builds.length, 1);
  assert.equal(run.builds[0].boundary.before, "209/200"); // at its own stamp, 1.045 (ruling R2)
  assert.deepEqual(replay(composed, { runtimes, packages }, run.record()).diagnostics, []);
});

/** A consumer whose step throws from T = 1/2 while `broken.now`; producer and consumer tick every 1/8. */
function backlog() {
  const broken = { now: true };
  const { composed, runtimes } = pair({
    prodClock: { tick: 1 / 8 }, consClock: { tick: 1 / 8 }, per: 1, max: 1,
    consStep: (/** @type {any} */ s, /** @type {any} */ c) => { if (broken.now && c.T >= 0.5) throw new Error("bug"); return { got: [...s.got, ...c.inputs.e.map((/** @type {any} */ r) => r.n)], Ts: s.Ts, biggest: Math.max(s.biggest, c.inputs.e.length) }; },
  });
  return { composed, runtimes, broken, packages: [{ name: "cons", content: "sha256-A" }] };
}

test("a stopped part takes no Events: records sent to it are dropped and counted, and a restart begins with empty queues", () => {
  const { composed, runtimes, broken, packages } = backlog();
  const run = createRun(composed, { runtimes, dev: false, packages });
  run.runUntil(1);
  assert.deepEqual(run.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code}@${d.T}`), ["N004@1/2"]);
  broken.now = false; // the host fixed the package's step; the rebuild carries the new package key
  run.input({ kind: "rebuild", part: "b", record: composed.parts[1].record, package: { content: "sha256-B" } });
  run.runUntil(2);
  assert.equal(run.builds[0].ok, true);
  assert.equal(run.snapshot("b").revision, 2);
  // the record pushed at 1/2 went to the step that threw; the four pushed while b was stopped are gone; b takes from 9/8 on
  assert.deepEqual(run.state("b").got, [9, 10, 11, 12, 13, 14, 15, 16]);
  assert.deepEqual(run.diagnostics.filter((d) => d.code === "N002"), []);
  assert.deepEqual(run.stats().stopped, { "a.out.e → b.in.e": 4 });
  assert.deepEqual(run.stats().dropped, {});
  const n001 = run.diagnostics.filter((d) => d.code === "N001");
  assert.equal(n001.length, 1);
  assert.equal(n001[0].severity, "warning");
  assert.equal(n001[0].part, "b");
  assert.equal(n001[0].T, "5/8");
  assert.match(n001[0].message, /a\.out\.e → b\.in\.e: b is stopped, so it takes no Events: 1 record was dropped here; stats\(\)\.stopped counts every one/);
  // a rewind past the stop restores the counts as they stood (it replays with the step broken, as it was then)
  broken.now = true;
  run.rewind(0.75);
  assert.deepEqual(run.stats().stopped, { "a.out.e → b.in.e": 2 });
  broken.now = false;
  run.input({ kind: "rebuild", T: 9 / 8, part: "b", record: composed.parts[1].record, package: { content: "sha256-B" } });
  run.runUntil(2);
  assert.deepEqual(run.stats().stopped, { "a.out.e → b.in.e": 4 });
  assert.deepEqual(run.state("b").got, [9, 10, 11, 12, 13, 14, 15, 16]);
});

test("a part whose init failed takes no Events either: its records are dropped and counted", () => {
  const { composed, runtimes } = pair({ prodClock: { tick: 1 / 8 }, consClock: { tick: 1 / 8 }, per: 1, max: 1 });
  const bad = { ...runtimes[1], init: () => { throw new Error("bad init"); } };
  const run = createRun(composed, { runtimes: [runtimes[0], bad], dev: false });
  run.runUntil(1);
  assert.deepEqual(run.stats().stopped, { "a.out.e → b.in.e": 9 });
});

test("R3: records dropped to a stopped part are noted once per wire per stop: a restart clears the note", () => {
  const { composed, runtimes, packages } = backlog(); // b stays broken: restarted at 9/8, it stops again there
  const run = createRun(composed, { runtimes, dev: false, packages });
  run.runUntil(1);
  run.input({ kind: "rebuild", part: "b", record: composed.parts[1].record, package: { content: "sha256-B" } });
  run.runUntil(2);
  assert.deepEqual(run.diagnostics.map((d) => `${d.code}@${d.T}`), ["N004@1/2", "N001@5/8", "N004@9/8", "N001@5/4"]);
  assert.deepEqual(run.stats().stopped, { "a.out.e → b.in.e": 11 });
  // without a restart, the second stop's drops are not noted again
  run.runUntil(3);
  assert.equal(run.diagnostics.length, 4);
  // a rewind between the two stops restores the note as it stood (and drops the later rebuild: a new branch)
  run.rewind(1);
  run.input({ kind: "rebuild", part: "b", record: composed.parts[1].record, package: { content: "sha256-B" } });
  run.runUntil(2);
  assert.deepEqual(run.diagnostics.map((d) => `${d.code}@${d.T}`), ["N004@1/2", "N001@5/8", "N004@9/8", "N001@5/4"]);
});

/** A 1/8 s part that throws once k reaches 3 unless its param v is 2, fixed at 1.01 by a rebuild; `slow` adds a 1 s ticker. */
function restartWith(/** @type {boolean} */ slow) {
  const t = tiny("tk", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 8 }), init: () => ({ k: 0 }), step: (/** @type {any} */ s, /** @type {any} */ c) => { if (s.k >= 3 && c.record.params?.v?.value !== 2) throw new Error("boom"); return { k: s.k + 1 }; } });
  const x = ticker("slow", { tick: 1 });
  const runtimes = [t.runtime, x.runtime];
  let c = workbench("c").part(/** @type {any} */ (t.grammar("tk")));
  if (slow) c = c.part(x.part);
  const composed = composedFrom(c.show("state"));
  const fixed = composedFrom(workbench("c").part(/** @type {any} */ (t.grammar("tk")).param("v", { value: 2 })).show("state")).parts[0].record;
  const fix = { kind: "rebuild", T: 1.01, part: "tk", record: fixed };
  return { composed, runtimes, fix };
}

test("R2: a restart takes effect at its own stamp, so an unrelated part's clock does not delay the restarted part's first instant", () => {
  /** @param {any} run */
  const tkInstants = (run) => run.hashes.filter((/** @type {any} */ h, /** @type {number} */ i) => i === 0 || h.parts.tk !== run.hashes[i - 1].parts.tk).map((/** @type {any} */ h) => h.T);
  const alone = restartWith(false), withTicker = restartWith(true);
  const a = createRun(alone.composed, { runtimes: alone.runtimes, dev: false, inputs: [alone.fix] });
  a.runUntil(2.5);
  const b = createRun(withTicker.composed, { runtimes: withTicker.runtimes, dev: false, inputs: [withTicker.fix] });
  b.runUntil(2.5);
  assert.deepEqual(b.builds[0].boundary, { after: "1", before: "101/100" });
  assert.deepEqual(a.builds[0].boundary, { after: "3/8", before: "101/100" });
  assert.equal(b.hashes.find((h) => h.T === "9/8") !== undefined, true, "the restarted part steps at 9/8");
  assert.deepEqual(tkInstants(b), tkInstants(a));
  assert.equal(b.state("tk").k, a.state("tk").k);
  for (const cuts of [[1.01, 2.5], [1, 1.005, 1.2, 2.5], [1.125, 2.5]]) {
    const r = createRun(withTicker.composed, { runtimes: withTicker.runtimes, dev: false, inputs: [withTicker.fix] });
    for (const t of cuts) r.runUntil(t);
    assert.equal(sig(r), sig(b), `cuts ${cuts}`);
  }
  const live = createRun(withTicker.composed, { runtimes: withTicker.runtimes, dev: false });
  live.runUntil(1.005);
  live.input({ ...withTicker.fix });
  live.runUntil(2.5);
  assert.equal(sig(live), sig(b));
  assert.deepEqual(replay(withTicker.composed, { runtimes: withTicker.runtimes, dev: false }, live.record()).diagnostics, []);
});

test("R2 on a display run whose frame part waits on a frame not yet logged: an instant that runs anyway lets the restart land at its stamp", () => {
  const { composed: c0, runtimes: r0, fix } = restartWith(true);
  const fp = tiny("fp", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } }, { clock: () => ({ frame: true }), init: () => ({ k: 0 }), step: (/** @type {any} */ s) => ({ k: s.k + 1 }) });
  const runtimes = [...r0, fp.runtime];
  const composed = { ...c0, parts: [...c0.parts, composedFrom(workbench("x").part(/** @type {any} */ (fp.grammar("fp"))).show("state")).parts[0]] };
  const run = createRun(composed, { runtimes, frames: "display", dev: false, inputs: [fix] });
  run.advance(2.5); // from the log alone: no frame logged after T = 0, so fp waits; the 1 s ticker still runs
  assert.deepEqual(run.builds[0].boundary, { after: "1", before: "101/100" });
  assert.ok(run.hashes.some((h) => h.T === "9/8"), run.hashes.map((h) => h.T).join(" "));
});

test("step() with no part due and none restarted applies the whole log and returns null; a later input before it says so plainly", () => {
  const t = tiny("tk", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: { x: { seam: "Event<{ v: f64 = 0 }>", note: "n" } } } },
    { clock: () => ({ tick: 1 / 4 }), events: { in: { x: 8 } }, init: () => { throw new Error("bad init"); }, step: (/** @type {any} */ s) => ({ k: s.k + 1 }) });
  const runtimes = [t.runtime];
  const composed = composedFrom(workbench("c").part(/** @type {any} */ (t.grammar("tk"))).show("state"));
  const run = createRun(composed, { runtimes, dev: false, inputs: [{ kind: "in", T: 50, part: "tk", name: "x", value: {} }] });
  assert.equal(run.step(), null);
  assert.equal(run.seconds, 50);
  assert.throws(() => run.input({ kind: "in", T: 10, part: "tk", name: "x", value: {} }), /an input stamped 10 comes before one already applied, at 50 \(the run is at 50\)/);
  assert.equal(run.input({ kind: "in", T: 60, part: "tk", name: "x", value: {} }).T.n, 60);
});

// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// A run in which no tick or frame part is running makes one instant at T = 0, at which every running demand part steps
// once, in wire order (the integrator at Ben's word, 2026-11-29, issue EVZck1), so a glue of two timeless packages
// shows its first state at load, not after a person's first input. "The instant is read from the log and the parts
// alone, so a replay, a chunked run and a rewind make the same ones" (kit/run README, "A demand part").
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { name, data, run as runProgram } from "../../define/index.js";
import { tiny, pair, ticker, composedFrom } from "./helpers.js";

const D = { demand: true };
const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const Ts = (run) => run.hashes.map((h) => h.T);

/** Two demand parts wired by value: `a` (an output v from its size, or its param) and `b` reads it. */
function rig(clkA = D, clkB = D, initA) {
  const A = tiny("prod", { state: { v: "f64", n: "f64" }, inputs: false, slots: { param: PARAM }, ports: { out: { v: { seam: "f64", from: "v" } } } },
    { clock: () => clkA, init: initA ?? ((r) => ({ v: r.size ?? 0, n: 0 })), step: (s, c) => ({ v: c.params.speed === 5 ? s.v : c.params.speed, n: s.n + 1 }) });
  const B = tiny("cons", { state: { seen: "f64", n: "f64", Ts: "f64" }, ports: { in: { v: { seam: "f64", default: -1 } } } },
    { clock: () => clkB, init: () => ({ seen: -99, n: 0, Ts: -1 }), step: (s, c) => ({ seen: c.inputs.v, n: s.n + 1, Ts: c.T }) });
  const mk = (size) => A.grammar("a").size(size).param("speed", { value: 5, min: 0, max: 100 }).build();
  const a = A.grammar("a").size(5).param("speed", { value: 5, min: 0, max: 100 }), b = B.grammar("b");
  const composed = composedFrom(workbench("w").part(a).part(b).wire(a.out.v, b.in.v).show("state"));
  const runtimes = [A.runtime, B.runtime];
  return { composed, runtimes, mk, make: (inputs) => createRun(composed, { runtimes, inputs }) };
}
const param = (T, value) => ({ kind: "param", T, part: "a", name: "speed", value });

test("two demand parts wired by value, no input: one instant at 0, a then b in wire order, b reads a's value", () => {
  const r = rig();
  const run = r.make();
  run.runUntil(2);
  assert.deepEqual(Ts(run), ["0"]);
  assert.equal(run.state("a").n, 1);
  assert.deepEqual(run.state("b"), { seen: 5, n: 1, Ts: 0 }, "b stepped at 0 on a's committed value, not at its init");
  assert.equal(run.diagnostics.length, 0);
});

test("a chunked run, a replay and a rewind make the instant at 0 the one-go run makes, once", () => {
  const r = rig();
  const inputs = [param(1, 50)];
  const whole = r.make(inputs);
  whole.runUntil(2);
  assert.deepEqual(Ts(whole), ["0", "1"]);
  const chunked = r.make(inputs);
  for (const t of [0, 0, 0.25, 0.5, 1, 1.5, 2]) chunked.runUntil(t);
  assert.equal(JSON.stringify(chunked.hashes), JSON.stringify(whole.hashes));
  const stepped = r.make(inputs);
  for (let i = 0; i < 5; i++) stepped.step();
  assert.equal(JSON.stringify(stepped.hashes), JSON.stringify(whole.hashes), "step() makes the same two and then none");
  const rp = replay(r.composed, { runtimes: r.runtimes }, JSON.parse(JSON.stringify(whole.record())));
  assert.deepEqual(rp.diagnostics, []);
  assert.equal(rp.ok, true);
  for (const t of [0, 0.5, 1, 1.5]) {
    const again = r.make(inputs);
    again.runUntil(2);
    again.rewind(t);
    if (t < 1) again.input(param(1, 50)); // a rewind drops the inputs stamped after it
    again.runUntil(2);
    assert.equal(JSON.stringify(again.hashes), JSON.stringify(whole.hashes), `rewound to ${t}, then run on`);
    assert.deepEqual(again.state("b"), whole.state("b"));
  }
});

test("a rewind to 0 stands at the instant at 0, and a checkpoint does not double it", () => {
  const r = rig();
  const run = r.make();
  run.runUntil(3);
  run.rewind(0);
  assert.deepEqual(Ts(run), ["0"]);
  assert.equal(run.state("a").n, 1);
  assert.equal(run.state("b").n, 1);
  run.runUntil(3);
  assert.deepEqual(Ts(run), ["0"]);
  assert.equal(run.state("a").n, 1);
});

test("it is made once: a rebuild, a restart and a later run make no second instant at 0", () => {
  const r = rig();
  const run = r.make([{ kind: "rebuild", T: 3, part: "a", record: r.mk(7) }]);
  run.runUntil(2);
  assert.deepEqual(Ts(run), ["0"]);
  run.runUntil(5);
  assert.deepEqual(Ts(run), ["0", "3"]);
  assert.equal(run.state("b").seen, 7);
  assert.equal(run.state("b").n, 2);
});

test("a mixed run is unchanged: its clocked parts make the instants, and demand parts step there", () => {
  const r = rig({ tick: 0.5 }, D);
  const run = r.make();
  run.runUntil(2);
  assert.deepEqual(Ts(run), ["0", "1/2", "1", "3/2", "2"]);
  const beat = ticker("beat", { tick: 1 / 4 });
  const only = createRun(composedFrom(workbench("mix").part(beat.part).show("state")), { runtimes: [beat.runtime] });
  only.runUntil(0.5);
  assert.deepEqual(Ts(only), ["0", "1/4", "1/2"]);
});

test("when the last clocked part has stopped in a mixed run, the old rule holds: no instant at 0 is made then", () => {
  const stopper = tiny("stopper", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 0.5 }), init: () => ({ k: 0 }), step: (s) => { if (s.k >= 1) throw new Error("done"); return { k: s.k + 1 }; } });
  const B = tiny("cons", { state: { n: "f64" }, ports: { in: { v: { seam: "f64", default: -1 } } } }, { clock: () => D, init: () => ({ n: 0 }), step: (s) => ({ n: s.n + 1 }) });
  const runtimes = [stopper.runtime, B.runtime];
  const composed = composedFrom(workbench("m").part(stopper.grammar("s")).part(B.grammar("b")).show("state"));
  const run = createRun(composed, { runtimes });
  run.runUntil(3);
  assert.deepEqual(Ts(run), ["0", "1/2"], "the clocked part's instants, then its stop at 1/2: no second instant at 0, and no input, so no more");
  assert.equal(run.diagnostics.some((d) => d.part === "s"), true, "the ticker stopped");
  assert.equal(run.state("b").n, 1, "stepped at 0, and woke for nothing since");});

test("an input stamped at exactly 0 shares the instant at 0; an unstamped input before any runUntil is stamped 0 too", () => {
  const r = rig();
  const stamped = r.make([param(0, 50)]);
  stamped.runUntil(1);
  assert.deepEqual(Ts(stamped), ["0"], "one instant, not two");
  assert.equal(stamped.state("b").seen, 50, "the param input is applied at it");
  const loose = r.make();
  const e = loose.input({ kind: "param", part: "a", name: "speed", value: 50 });
  assert.equal(e.T.n, 0, "stamped at the next instant, which is 0, as run.T is 0 in a run of the same log made in one go");
  loose.runUntil(1);
  assert.equal(JSON.stringify(loose.hashes), JSON.stringify(stamped.hashes));
  assert.deepEqual(loose.state("b"), stamped.state("b"));
  const late = r.make();
  late.runUntil(2);
  const l = late.input({ kind: "param", part: "a", name: "speed", value: 50 });
  assert.equal(l.T.n / l.T.d, 2, "after the instant at 0 has run, an unstamped input is stamped run.T, as before");
  late.runUntil(3);
  assert.deepEqual(Ts(late), ["0", "2"]);
});

test("a demand part whose init failed does not step at 0; the others do, and a run with no running part makes no instant", () => {
  const bad = rig(D, D, () => { throw new Error("no init"); });
  const run = bad.make();
  run.runUntil(1);
  assert.equal(run.state("a"), null);
  assert.deepEqual(run.state("b").n, 1, "b still steps at 0, reading the default of an unwired port");
  assert.equal(run.state("b").seen, -1);
  const allFailed = tiny("only", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } }, { clock: () => D, init: () => { throw new Error("no init"); }, step: (s) => s });
  const c = composedFrom(workbench("f").part(allFailed.grammar("o")).show("state"));
  const dead = createRun(c, { runtimes: [allFailed.runtime] });
  dead.runUntil(1);
  assert.deepEqual(Ts(dead), [], "no running part, no instant");
});

test("queues: a demand producer's records at the instant at 0 stay inside the consumer's bound, delayed or not (N002)", () => {
  for (const wire of [undefined, { delay: true }]) {
    const { composed, runtimes } = pair({ prodClock: D, consClock: D, wire, per: 3, max: 3 });
    const run = createRun(composed, { runtimes, inputs: [{ kind: "rebuild", T: 1, part: "a", record: composed.parts[0].record }] });
    run.runUntil(2);
    assert.deepEqual(run.diagnostics.filter((d) => d.code === "N002" || d.code === "S116"), [], JSON.stringify(wire));
    assert.deepEqual(Ts(run), ["0", "1"], "the rebuild of a running demand part makes its own instant at 1, as before; the one at 0 is not doubled");
  }
  const undelayed = pair({ prodClock: D, consClock: D, per: 3, max: 3 });
  const run = createRun(undelayed.composed, { runtimes: undelayed.runtimes });
  run.runUntil(1);
  assert.deepEqual(run.state("b").got, [0, 1, 2], "undelayed: taken at 0 in the same instant");
  const late = pair({ prodClock: D, consClock: D, wire: { delay: true }, per: 3, max: 3 });
  const l = createRun(late.composed, { runtimes: late.runtimes });
  l.runUntil(1);
  assert.deepEqual(l.state("b").got, [], "delayed: waits for the next instant, which only an input makes (N014 says so)");
  assert.deepEqual(l.diagnostics.map((d) => d.code), ["N014"]);
  assert.match(l.diagnostics[0].message, /instant at 0 and the inputs' stamps/, "N014 names the instant at 0 beside the inputs'");
});

test("a log recorded before this change replays with N005 at its first instant: the record has no instant at 0 (no compatibility switch)", () => {
  const r = rig();
  const run = r.make([param(0.5, 50)]);
  run.runUntil(1);
  const record = JSON.parse(JSON.stringify(run.record()));
  assert.deepEqual(record.hashes.map((h) => h.T), ["0", "1/2"]);
  assert.equal(replay(r.composed, { runtimes: r.runtimes }, record).ok, true, "a record made now replays clean");
  const old = { ...record, hashes: record.hashes.slice(1) };
  const rp = replay(r.composed, { runtimes: r.runtimes }, old);
  assert.deepEqual(rp.diagnostics.map((d) => d.code), ["N005"]);
  assert.match(rp.diagnostics[0].message, /the record has 1\/2 where the replay has 0/);
});

test("the instant at 0 is not made late: a part restarted by an input stamped after 0 makes none, and a rewind before that input stands where the one-go run does", () => {
  // the only part fails init until its build-time param is set; the param input restarts it between instants (it
  // reaches no running demand part, so it makes no instant of its own)
  const C = tiny("late", { state: { built: "f64", n: "f64", T: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => D, init: (r) => { if (!r.size) throw new Error("no size"); return { built: r.size, n: 0, T: -1 }; }, step: (s, c) => ({ ...s, n: s.n + 1, T: c.T }) });
  const program = ($) => C.grammar("b").param("level", { value: 0 }).size($.level * 10);
  const runtimes = [C.runtime];
  const composed = composedFrom(workbench("w").part(program({ level: 0 })).show("state"));
  const build = (values = {}) => runProgram(program, { values }).record;
  const rec = { ...composed, parts: composed.parts.map((p) => ({ ...p, record: build() })) };
  const make = (inputs) => createRun(rec, { runtimes, build: (_p, v) => build(v), inputs });
  const fix = (T) => ({ kind: "param", T, part: "b", name: "level", value: 1 });
  const run = make([fix(2)]);
  run.runUntil(1);
  assert.equal(run.state("b"), null, "init failed");
  run.runUntil(3);
  assert.equal(run.state("b").built, 10, "the param input restarted the part");
  assert.deepEqual(Ts(run), [], "no instant stamped 0 after an input stamped 2 was applied");
  const whole = make([fix(2)]);
  whole.runUntil(1);
  run.rewind(1);
  assert.deepEqual(run.log.inputs, [], "a rewind to 1 drops the input stamped 2");
  assert.deepEqual(run.state("b"), whole.state("b"), "and stands where the one-go run to 1 stands: not restarted");
  // one stamped exactly 0 is applied at 0, so the instant at 0 follows it, in one go and in pieces
  const zero = make([fix(0)]);
  zero.runUntil(1);
  assert.deepEqual(Ts(zero), ["0"]);
  assert.deepEqual(zero.state("b"), { built: 10, n: 1, T: 0 });
  const pieces = make([fix(0)]);
  for (const t of [0, 0, 0.5, 1]) pieces.runUntil(t);
  assert.equal(JSON.stringify(pieces.hashes), JSON.stringify(zero.hashes));
  zero.rewind(0);
  assert.deepEqual(Ts(zero), ["0"]);
  assert.deepEqual(zero.state("b"), { built: 10, n: 1, T: 0 });
});

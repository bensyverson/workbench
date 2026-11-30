// What a run diagnostic says as data beside its message: the port and family member it concerns, what of the runtime
// it is about (a host places it in the runtime's file by that), and the remedy. Also `run.stopped(part)`, and N019,
// the warning for a `to` member with no part of the run behind it. A router and its instruments, a rack and the
// maze: nothing here is DMG's or fields'.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay, RUN_CODES } from "../index.js";
import { workbench, composedOf } from "../../workbench/index.js";
import { defineRuntime, run as runFile } from "../../define/index.js";
import { trapError } from "../../ir/index.js";
import { bell, board, rack, sender } from "../../define/fixtures/families.js";
import { bursts, mazeKit, mazeStep, fxKit, composedFrom } from "./helpers.js";

const demand = () => ({ demand: true });
const tick = (/** @type {number} */ s) => () => ({ tick: s });
/** The diagnostic's data, its message and where in time it was left out. @param {any} d */
const data = ({ message: _, T: __, revision: ___, severity: ____, ...rest }) => rest;

/**
 * A router, a bell and a pedal board; `push` is the router's step, and `held` says which instruments are parts.
 * @param {(events: any, n: number) => void} push @param {{ held?: boolean, keepFeet?: boolean }} [o]
 */
function routed(push, o = {}) {
  const Bell = bell(), Board = board(), Router = sender();
  const runtimes = [
    defineRuntime(Router, { clock: tick(1 / 8), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => { push(ctx.events.send, s.t); return { t: s.t + 1, level: 0 }; }, events: { out: { send: 1 } } }),
    defineRuntime(Bell, { clock: demand, init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { out: { rang: 1 }, in: { ring: 8 } } }),
    defineRuntime(Board, { clock: demand, init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { in: { stomp: 8, reset: 1 } } }),
  ];
  const low = /** @type {any} */ (Bell("low")), feet = /** @type {any} */ (Board("feet")).pedal("up", { travel: 1 });
  const desk = () => /** @type {any} */ (Router("r")).instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
  const file = () => {
    const r = desk();
    const c = workbench("w").part(r).part(low);
    return (o.held === false ? c.wireEach(r.out.send.low.ring ? r.out.send : r.out.send) : c.part(feet).wireEach(r.out.send)).show("state");
  };
  const { record, diagnostics } = runFile(o.held === false ? () => { const r = desk(); return workbench("w").part(r).part(low).wire(r.out.send.low.ring, low.in.ring).show("state"); } : file);
  // run() gives the check's warnings too: with one instrument no part, its member is uncovered
  assert.deepEqual(diagnostics.map((/** @type {any} */ d) => [d.code, d.severity]), o.held === false ? [["S126", "warning"]] : []);
  const composed = composedOf(/** @type {Record<string, any>} */ (record)).composed;
  return { composed, runtimes, desk, low, run: () => createRun(composed, { runtimes }) };
}

test("N018: the port, the name pushed to as the member, that the push is at fault, and the members there are", () => {
  const run = routed((send, n) => { if (n === 1) send["low.rnig"].push({ pitch: 1 }); }).run();
  run.runUntil(0.5);
  assert.deepEqual(run.diagnostics.map(data), [{
    code: "N018", part: "r", port: "out.send", member: "low.rnig", runtime: "push",
    fix: "push to a member of out.send: low.ring, feet.stomp.up",
  }]);
});

test("N018 from a family replaced whole names the stray member too", () => {
  const run = routed((send) => { send["low.ring"].push({ pitch: 1 }); send.extra = []; }).run();
  run.runUntil(0);
  assert.equal(run.diagnostics[0].code, "N018");
  assert.equal(/** @type {any} */ (run.diagnostics[0]).member, "extra");
});

test("N002 past a member's max: the port, the member, the declared max, and both remedies", () => {
  const run = routed((send) => { send["low.ring"].push({ pitch: 1 }, { pitch: 2 }); }).run();
  run.runUntil(0);
  assert.deepEqual(run.diagnostics.map(data), [{
    code: "N002", part: "r", port: "out.send", member: "low.ring", runtime: "max",
    fix: "push at most 1 a step into each member, or raise events.out.send in the runtime",
  }]);
});

test("N002 for a record that does not fit the input a to member names: the member, and the seam to fit", () => {
  const run = routed((send) => { send["low.ring"].push({ pich: 1 }); }).run();
  run.runUntil(0);
  const [d] = /** @type {any[]} */ (run.diagnostics);
  assert.deepEqual(data(d), {
    code: "N002", part: "r", port: "out.send", member: "low.ring", runtime: "push",
    fix: "push a record that fits low.in.ring, Event<{ pitch: f64, velocity: f64 = 1 }>; a field with a default may be left out",
  });
});

test("N002 past a plain output's max has a port and no member", () => {
  const M = mazeKit({ max: 1, step: (/** @type {any} */ s, /** @type {any} */ c) => { c.events.picked.push({ at: [1, 1] }, { at: [2, 1] }); return mazeStep(s, c); } });
  const { composed, runtimes } = bursts({ maze: M, fx: fxKit() });
  const run = createRun(composed, { runtimes });
  run.runUntil(1 / 8);
  assert.deepEqual(data(run.diagnostics[0]), { code: "N002", part: "level", port: "out.picked", runtime: "max", fix: "push at most 1 a step, or raise events.out.picked in the runtime" });
});

test("N002 for more records ready than an Event input declares: the input, its declared max, and a remedy", () => {
  const Board = board(), Bell = bell();
  const runtimes = [
    defineRuntime(Bell, { clock: tick(1 / 20), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => { ctx.events.rang.push({ pitch: 1 }); return s; }, events: { out: { rang: 1 }, in: { ring: 8 } } }),
    defineRuntime(Board, { clock: () => ({ frame: true }), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { in: { stomp: 2, reset: 1 } } }),
  ];
  const a = /** @type {any} */ (Bell("a")), feet = /** @type {any} */ (Board("feet")).pedal("up", { travel: 1 });
  const composed = composedFrom(workbench("w").part(a).part(feet).wire(a.out.rang, feet.in.stomp.up).show("state"));
  const run = createRun(composed, { runtimes, frames: "display", catchUp: 0.1, dev: false, inputs: [{ kind: "frame", T: 0.1 }, { kind: "frame", T: 0.5 }] });
  run.runUntil(1);
  const d = /** @type {any} */ (run.diagnostics.find((x) => x.code === "N002"));
  assert.deepEqual(data(d), {
    code: "N002", part: "feet", port: "in.stomp", member: "up", runtime: "max",
    fix: "raise events.in.stomp in the runtime, or give the wire an overflow policy: .wire(<from>, <to>, { overflow: \"keepLast\" })",
  });
});

test("N002 for in inputs past the max of an input no wire feeds names no wire to change", () => {
  const Board = board();
  const runtimes = [defineRuntime(Board, { clock: tick(1), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { in: { stomp: 2, reset: 1 } } })];
  const composed = composedFrom(workbench("w").part(/** @type {any} */ (Board("feet")).pedal("up", { travel: 1 })).show("state"));
  const run = createRun(composed, { runtimes });
  run.runUntil(0);
  for (const T of [0.2, 0.3, 0.4]) run.input({ kind: "in", T, part: "feet", name: "stomp.up", value: {} });
  run.runUntil(1);
  const d = /** @type {any} */ (run.diagnostics.find((x) => x.code === "N002"));
  assert.equal(d.fix, "raise events.in.stomp in the runtime, or send in.stomp.up at most 2 records between two steps of feet");
});

test("the fix for a throw that is no read of a missing value does not tell the author to guard the read", () => {
  const M = mazeKit({ step: () => { throw new ReferenceError("score is not defined"); } });
  const { composed } = bursts({ maze: M });
  const run = createRun(composed, { runtimes: [M.runtime, fxKit().runtime] });
  run.runUntil(1 / 8);
  assert.equal(/** @type {any} */ (run.diagnostics[0]).fix, "change step where the message says it failed, so that it returns for whatever it can be handed");
});

test("a state that does not fit, memory outside it, a throw and a trap each say what ran and a remedy", () => {
  /** @param {(s: any, c: any) => any} step @param {Record<string, any>} [more] */
  const first = (step, more = {}) => {
    const M = mazeKit({ step });
    const { composed } = bursts({ maze: M });
    const run = createRun(composed, { runtimes: [M.runtime, fxKit().runtime], ...more });
    run.runUntil(1 / 8);
    return /** @type {any} */ (run.diagnostics[0]);
  };
  for (const [code, step, fix] of /** @type {Array<[string, (s: any, c: any) => any, RegExp]>} */ ([
    ["N002", (s) => ({ ...s, score: "lots" }), /^return a state that fits the Dialect's state/],
    ["N003", (s) => { s.score = 9; return s; }, /return a new state/],
    ["N004", () => { throw new Error("boom"); }, /./],
    ["N015", () => { throw trapError("cells", [4, 9], "p.breaks", 3, 100); }, /Kernel/],
  ])) {
    const d = first(step);
    assert.equal(d.code, code, d.message);
    assert.equal(d.runtime, "step", code);
    assert.match(d.fix, fix, code);
    assert.equal(d.port, undefined, code);
    assert.equal(d.member, undefined, code);
  }
  let calls = 0;
  const twice = first((s) => ({ ...s, score: ++calls }));
  assert.equal(twice.code, "N003");
  assert.match(twice.fix, /ctx\.rng/);
  const F = fxKit();
  const R = defineRuntime(F.grammar, { clock: () => ({ tick: 1 / 30 }), init: () => { throw new Error("no"); }, step: (/** @type {any} */ s) => s, events: { in: { burst: 8 } } });
  const r = createRun(bursts({ fx: F }).composed, { runtimes: [mazeKit().runtime, R] });
  const d = /** @type {any} */ (r.diagnostics[0]);
  assert.deepEqual([d.code, d.runtime], ["N004", "init"]);
  assert.match(d.fix, /init/);
});

test("run.stopped(part): the code and instant of what stopped it, null while it runs, and it follows a rewind and a rebuild", () => {
  const g = routed((send, n) => { if (n === 2) send["low.rnig"].push({ pitch: 1 }); });
  const run = createRun(g.composed, { runtimes: g.runtimes, checkpointEvery: 1 / 8 });
  run.runUntil(1 / 8);
  assert.equal(run.stopped("r"), null);
  run.runUntil(0.5);
  assert.deepEqual(run.stopped("r"), { code: "N018", T: "1/4" });
  assert.equal(run.stopped("low"), null);
  assert.throws(() => run.stopped("nobody"), /the run has no part 'nobody'/);
  run.rewind(1 / 8);
  assert.equal(run.stopped("r"), null);
  run.runUntil(0.5);
  assert.deepEqual(run.stopped("r"), { code: "N018", T: "1/4" });
  // a rebuild that changes the build restarts it
  run.input({ kind: "rebuild", part: "r", T: 0.75, record: /** @type {any} */ (g.desk()).route("three", /** @type {any} */ (g.low).in.ring).build() });
  run.runUntil(0.75);
  assert.equal(run.builds.at(-1)?.ok, true, JSON.stringify(run.builds));
  assert.equal(run.stopped("r"), null);
});

test("run.stopped of a part whose init threw is at no instant", () => {
  const F = fxKit();
  const R = defineRuntime(F.grammar, { clock: () => ({ tick: 1 / 30 }), init: () => { throw new Error("no"); }, step: (/** @type {any} */ s) => s, events: { in: { burst: 8 } } });
  const run = createRun(bursts({ fx: F }).composed, { runtimes: [mazeKit().runtime, R] });
  assert.deepEqual(run.stopped("fx"), { code: "N004", T: null });
});

test("N019: a to member naming an input of no part of the run is a warning, once, naming the member; the run goes on", () => {
  const g = routed((send) => { send["feet.stomp.up"].push({ nonsense: true }); }, { held: false });
  const run = g.run();
  assert.deepEqual(run.diagnostics.map((d) => [d.code, d.severity, d.part, d.T]), [["N019", "warning", "r", null]]);
  const [d] = /** @type {any[]} */ (run.diagnostics);
  assert.deepEqual([d.port, d.member], ["out.send", "feet.stomp.up"]);
  assert.match(d.message, /feet\.in\.stomp\.up/);
  assert.match(d.message, /not checked/);
  assert.match(d.fix, /feet/);
  run.runUntil(1);
  assert.equal(run.diagnostics.length, 1, "said once, whatever is pushed");
  assert.equal(run.stopped("r"), null);
  assert.ok(replay(g.composed, { runtimes: g.runtimes }, run.record()).ok);
  assert.ok(Object.hasOwn(RUN_CODES, "N019"));
});

test("a router with every instrument a part has no N019", () => {
  const run = routed(() => {}).run();
  run.runUntil(0.5);
  assert.deepEqual(run.diagnostics, []);
});

test("N019 where another Program of that name is a part does not tell the author to compose a second one", { skip: "to file: rev-diag N019 fix with a part of that name" }, () => {
  const Board = board(), Bell = bell(), Router = sender();
  const runtimes = [
    defineRuntime(Router, { clock: tick(1), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { out: { send: 1 } } }),
    defineRuntime(Bell, { clock: demand, init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { out: { rang: 1 }, in: { ring: 8 } } }),
  ];
  const feet = /** @type {any} */ (Board("feet")).pedal("up", { travel: 1 });
  const r = /** @type {any} */ (Router("r")).instrument(feet).route("two", feet.in.stomp.up);
  const composed = composedFrom(workbench("w").part(r).part(Bell("feet")).show("state"));
  const [d] = /** @type {any[]} */ (createRun(composed, { runtimes }).diagnostics);
  assert.equal(d.code, "N019");
  // a part named 'feet' is there already: a second is S101
  assert.doesNotMatch(d.fix, /^compose the Program named 'feet' as a part/);
});

test("a rebuild that adds a to member with no part behind it warns of that member alone, and a rewind past it takes it back", () => {
  const g = routed(() => {}, { held: false });
  const run = createRun(g.composed, { runtimes: g.runtimes, checkpointEvery: 1 / 8 });
  const far = /** @type {any} */ (bell()("far"));
  const record = /** @type {any} */ (g.desk()).instrument(far).route("three", far.in.ring).build();
  run.input({ kind: "rebuild", part: "r", T: 0.5, record });
  run.runUntil(1);
  assert.equal(run.builds.at(-1)?.ok, true, JSON.stringify(run.builds));
  assert.deepEqual(run.diagnostics.map((d) => /** @type {any} */ (d).member), ["feet.stomp.up", "far.ring"]);
  run.rewind(0.25);
  assert.deepEqual(run.diagnostics.map((d) => /** @type {any} */ (d).member), ["feet.stomp.up"]);
});

test("an in input to a member the record no longer has, and records dropped with it, name the member", () => {
  const Rack = rack();
  const make = (/** @type {string[]} */ channels) => channels.reduce((b, c) => /** @type {any} */ (b).channel(c), /** @type {any} */ (Rack("drums")));
  const runtimes = [defineRuntime(Rack, { clock: tick(1), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { out: { peak: 1 }, in: { cue: 8 } } })];
  const composed = composedFrom(workbench("w").part(make(["kick", "hat"])).show("state"));
  const run = createRun(composed, { runtimes });
  run.runUntil(0);
  run.input({ kind: "in", T: 0.4, part: "drums", name: "cue.hat", value: {} });
  run.input({ kind: "rebuild", part: "drums", T: 0.5, record: make(["kick"]).build() });
  run.input({ kind: "in", T: 0.75, part: "drums", name: "cue.hat", value: {} });
  run.runUntil(1);
  assert.deepEqual(run.diagnostics.map((d) => [d.code, /** @type {any} */ (d).port, /** @type {any} */ (d).member]), [["N001", "in.cue", "hat"], ["N011", "in.cue", "hat"]]);
  assert.equal(sender().dialect.name, "sender");
});

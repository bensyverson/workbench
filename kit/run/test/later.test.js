// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// A rewind that keeps the later history (Ben, 2026-11-30, issue GNonB7): `rewind(t, { keepLater: true })` takes what
// was logged after t out of the log and holds it; runUntil, step and the driver play it back as they pass it, and
// `dropLater()` discards it. run.later is the T it reaches, or null. What is held is not in the log, so nothing judges
// it as waiting and a record of the run replays.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, createDriver, replay } from "../index.js";
import { run as runProgram } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { qText, toNumber } from "../../define/rational.js";
import { tiny, ticker, composedFrom } from "./helpers.js";

/** A part that adds its param v each step and keeps the values of the `in` input e, on a clock, beside a ticker. */
function scene(clock = { tick: 1 / 8 }, { clockNone = false } = {}) {
  const P = tiny("p", { state: { k: "f64", got: "f64" }, inputs: false, ports: { out: {}, in: { e: { seam: "Event<{ n: f64 }>" } } } },
    { clock: () => clock, init: () => ({ k: 0, got: 0 }), step: (s, c) => ({ k: s.k + c.params.v, got: s.got * 3 + c.inputs.e.reduce((a, r) => a + r.n, 0) }), events: { in: { e: 64 } } });
  const tk = ticker("tk", { tick: 1 / 4 });
  const runtimes = clockNone ? [P.runtime] : [P.runtime, tk.runtime];
  let c = workbench("c").part(P.grammar("p").param("v", { value: 1 }));
  if (clockNone) c = c.clock("none"); else c = c.part(tk.part);
  const composed = composedFrom(c.show("state"));
  return { composed, options: { runtimes } };
}
const param = (value) => ({ kind: "param", part: "p", name: "v", value });
const inp = (n) => ({ kind: "in", part: "p", name: "e", value: { n } });
const sig = (run) => JSON.stringify({ hashes: run.hashes, builds: run.builds, log: run.log.inputs, T: qText(run.T) });
const replays = (composed, options, run) => {
  const r = replay(composed, options, JSON.parse(JSON.stringify(run.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
};

/** A tick run with inputs at 0.5, 1 and 1.5 or so, run to 2. */
function played(clock) {
  const { composed, options } = scene(clock);
  const run = createRun(composed, options);
  run.runUntil(0.5);
  run.inputNow(param(5));
  run.inputNow(inp(2));
  run.runUntil(1);
  run.inputNow(inp(7));
  run.runUntil(1.5);
  run.inputNow(param(11));
  run.runUntil(2);
  return { composed, options, run };
}

test("tick run: a rewind that keeps holds the later inputs out of the log, and running forward plays them back to the same hashes", () => {
  const { composed, options, run } = played();
  const was = sig(run);
  assert.equal(run.later, null);
  run.rewind(0.75, { keepLater: true });
  assert.equal(toNumber(run.later), 2);
  assert.deepEqual(run.log.inputs.map((e) => e.value), [5, { n: 2 }], "what is held is not in the log");
  replays(composed, options, run);
  run.runUntil(1.2);
  assert.equal(toNumber(run.later), 2);
  replays(composed, options, run);
  run.runUntil(run.later);
  assert.equal(run.later, null);
  assert.equal(sig(run), was);
  replays(composed, options, run);
});

test("tick run: running past the end of the kept history plays it all, and a second rewind keeps it again", () => {
  const { composed, options, run } = played();
  const straight = played().run;
  straight.runUntil(3);
  run.rewind(0.25, { keepLater: true });
  run.rewind(0.75, { keepLater: true });
  run.rewind(0.1, { keepLater: true });
  assert.equal(toNumber(run.later), 2);
  run.runUntil(3);
  assert.equal(run.later, null);
  assert.equal(sig(run), sig(straight));
  replays(composed, options, run);
});

test("tick run: step plays the history one instant at a time", () => {
  const { composed, options, run } = played();
  const was = sig(run);
  run.rewind(0.25, { keepLater: true });
  let n = 0;
  while (run.later && n++ < 100) { run.step(); replays(composed, options, run); }
  assert.equal(sig(run), was);
});

test("rewind without keepLater drops, what was held included", () => {
  const { run } = played();
  run.rewind(1.2, { keepLater: true });
  run.rewind(0.75);
  assert.equal(run.later, null);
  assert.equal(run.log.inputs.length, 2);
  run.runUntil(2);
  assert.equal(run.params("p").v, 5, "the input at 1.5 does not come back");
});

test("dropLater discards what is held: it does not come back, and the run's T is the top", () => {
  const { composed, options, run } = played();
  run.rewind(0.75, { keepLater: true });
  run.dropLater();
  assert.equal(run.later, null);
  run.inputNow(inp(1));
  run.runUntil(2);
  assert.deepEqual(run.log.inputs.map((e) => e.value), [5, { n: 2 }, { n: 1 }]);
  assert.equal(run.params("p").v, 5);
  replays(composed, options, run);
});

test("run.refusal answers as if the history were dropped, and a question or a refused input leaves it held", () => {
  const { run } = played();
  const was = sig(run);
  run.rewind(0.75, { keepLater: true });
  assert.equal(run.refusal(param(3)), null);
  assert.equal(run.refusal({ kind: "param", part: "nope", name: "v", value: 1 })?.diagnostics[0].code, "N009");
  assert.throws(() => run.inputNow({ kind: "param", part: "nope", name: "v", value: 1 }), /N009|names no part/);
  assert.throws(() => run.input({ kind: "in", part: "p", name: "e", value: { n: "x" } }), /N012|does not fit/);
  assert.equal(toNumber(run.later), 2);
  run.runUntil(run.later);
  assert.equal(sig(run), was);
});

test("an input added while history is held and not dropped joins it, and the record still replays", () => {
  const { composed, options, run } = played();
  run.rewind(0.75, { keepLater: true });
  run.inputNow(inp(4));
  assert.equal(toNumber(run.later), 2);
  replays(composed, options, run);
  run.runUntil(2);
  replays(composed, options, run);
});

test("display run: Resume plays the kept frames back, logging none of its own until the history ends", () => {
  const { composed, options } = scene({ frame: true });
  const run = createRun(composed, { ...options, frames: "display" });
  const driver = createDriver(run);
  const frames = (n) => { for (let i = 0; i < n; i++) driver.frame(1 / 60); };
  frames(30);
  run.inputNow(param(5));
  frames(30);
  run.inputNow(inp(2));
  frames(30);
  const head = qText(run.T);
  const was = sig(run);
  const logged = run.log.inputs.filter((e) => e.kind === "frame").length;
  // forward by runUntil
  run.rewind(0.25, { keepLater: true });
  assert.ok(run.log.inputs.filter((e) => e.kind === "frame").length < logged);
  run.runUntil(0.7);
  replays(composed, options, run);
  run.runUntil(run.later);
  assert.equal(sig(run), was);
  // forward by Resume, at the display's pace
  run.rewind(0.25, { keepLater: true });
  driver.pause();
  driver.resume();
  let n = 0;
  while (run.later && n++ < 500) driver.frame(1 / 144);
  assert.equal(qText(run.T), head);
  assert.equal(sig(run), was, "no frame doubled and none added");
  replays(composed, options, run);
  // and on past it, the driver logs frames again
  frames(10);
  assert.ok(run.log.inputs.filter((e) => e.kind === "frame").length >= logged + 9);
  assert.deepEqual(run.hashes.slice(0, JSON.parse(was).hashes.length), JSON.parse(was).hashes);
  replays(composed, options, run);
});

test("display run: a frame that crosses the end of the history logs the next frame after it", () => {
  const { composed, options } = scene({ frame: true });
  const run = createRun(composed, { ...options, frames: "display" });
  const driver = createDriver(run);
  for (let i = 0; i < 30; i++) driver.frame(1 / 60);
  const was = JSON.parse(sig(run));
  run.rewind(0.4, { keepLater: true });
  driver.pause();
  driver.resume();
  for (let i = 0; i < 20; i++) driver.frame(1 / 60);
  assert.equal(run.later, null);
  assert.ok(Math.abs(run.seconds - (0.4 + 20 / 60)) < 0.003, String(run.seconds));
  assert.deepEqual(run.hashes.slice(0, was.hashes.length), was.hashes);
  const Ts = run.log.inputs.filter((e) => e.kind === "frame").map((e) => e.T);
  assert.equal(new Set(Ts).size, Ts.length);
  replays(composed, options, run);
});

test("display run: driver.step plays the history without logging a frame of its own", () => {
  const { composed, options } = scene({ frame: true });
  const run = createRun(composed, { ...options, frames: "display" });
  const driver = createDriver(run);
  for (let i = 0; i < 30; i++) driver.frame(1 / 60);
  const was = sig(run);
  run.rewind(0.25, { keepLater: true });
  driver.pause();
  let n = 0;
  while (run.later && n++ < 100) driver.step();
  assert.equal(sig(run), was);
  replays(composed, options, run);
});

test('clock "none": running forward, and a Resume, play the history to the same hashes', () => {
  const { composed, options } = scene({ demand: true }, { clockNone: true });
  const run = createRun(composed, { ...options, frames: "display" });
  const driver = createDriver(run);
  driver.frame(1 / 60);
  for (const e of [param(5), inp(2), param(7), inp(9)]) run.inputNow(e);
  const head = run.seconds;
  const was = sig(run);
  run.rewind(0.001, { keepLater: true });
  replays(composed, options, run);
  assert.equal(run.params("p").v, 5);
  run.runUntil(head);
  assert.equal(sig(run), was);
  run.rewind(0, { keepLater: true });
  driver.pause();
  driver.frame(1 / 60);
  assert.equal(toNumber(run.later), head, "paused: nothing plays");
  driver.resume();
  driver.frame(1 / 60);
  assert.equal(run.later, null);
  assert.equal(sig(run), was);
  replays(composed, options, run);
});

test('clock "none": run.input with no stamp is stamped as if the history were not there', () => {
  const { composed, options } = scene({ demand: true }, { clockNone: true });
  const run = createRun(composed, options);
  run.runUntil(0);
  for (const e of [param(5), param(7), param(9)]) run.inputNow(e);
  run.rewind(0.001, { keepLater: true });
  run.dropLater();
  const dropped = qText(run.input(inp(1)).T);
  const other = createRun(composed, options);
  other.runUntil(0);
  for (const e of [param(5), param(7), param(9)]) other.inputNow(e);
  other.rewind(0.001, { keepLater: true });
  assert.equal(qText(other.input(inp(1)).T), dropped);
});

/** A producer counting up, wired into a build-time param of a consumer. */
function wired() {
  const P = tiny("prod", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: 0 }), step: (s) => ({ n: Math.min(s.n + 1, 15) }) });
  const C = tiny("cons", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => ({ built: r.size ?? -1 }), step: (s) => s });
  const program = ($) => C.grammar("b").param("level", { value: 0 }).param("other", { value: 1 }).size($.level * 10);
  const a = P.grammar("a"), b = program({ level: 0 });
  const composed = composedFrom(workbench("w").part(a).part(b).wire(a.out.v, b.param.level).show("state"));
  const build = (values = {}) => runProgram(program, { values }).record;
  const rec = { ...composed, parts: composed.parts.map((p) => (p.name === "b" ? { ...p, record: build() } : p)) };
  return { composed: rec, options: { runtimes: [P.runtime, C.runtime], build: (_p, v) => build(v) } };
}

test("param wires: the history holds no input a wire made, and playing it back makes each once", () => {
  const { composed, options } = wired();
  const run = createRun(composed, options);
  run.runUntil(0.45);
  run.inputNow({ kind: "param", part: "b", name: "other", value: 2 });
  run.runUntil(1);
  const was = sig(run);
  run.rewind(0.2, { keepLater: true });
  assert.ok(run.log.inputs.every((e) => toNumber({ n: Number(e.T.split("/")[0]), d: Number(e.T.split("/")[1] ?? 1) }) <= 0.2));
  run.runUntil(run.later);
  assert.equal(sig(run), was);
  replays(composed, options, run);
});

// Changed with the timeline holding the Program (2026-12-02): the history used to hold no rebuild and to drop the params
// set before one that unset them. It holds rebuilds now, so each plays and unsets again where it did.
test("the history holds a rebuild: it plays again at its stamp, and unsets its params there", () => {
  const { composed, options } = scene();
  const run = createRun(composed, options);
  const record = run.composed.parts.find((p) => p.name === "p").record;
  const edited = { ...record, params: { v: { ...record.params.v, value: 20 } }, size: 3 };
  run.runUntil(0.5);
  run.inputNow(param(5));
  run.runUntil(1);
  run.inputNow({ kind: "rebuild", part: "p", record: edited, unset: ["v"] });
  run.runUntil(1.5);
  const was = sig(run);
  run.rewind(0.75, { keepLater: true });
  assert.equal(run.params("p").v, 5, "before the rebuild, the value set by hand");
  assert.ok(run.log.inputs.every((e) => e.kind !== "rebuild"), "what is held is not in the log");
  run.runUntil(run.later);
  assert.equal(sig(run), was);
  assert.equal(run.params("p").v, 20);
  replays(composed, options, run);
  // one set after that rebuild is kept
  const other = createRun(composed, options);
  other.runUntil(0.5);
  other.inputNow({ kind: "rebuild", part: "p", record: edited, unset: ["v"] });
  other.inputNow(param(5));
  other.runUntil(1);
  other.rewind(0.25, { keepLater: true });
  other.runUntil(other.later);
  assert.equal(other.params("p").v, 5);
  replays(composed, options, other);
});

test("a rebuild that did not take unset nothing, so the history keeps the params set before it", () => {
  const P = tiny("p", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 8 }), init: (r) => { if (r.size === 13) throw new Error("no"); return { k: 0 }; }, step: (s, c) => ({ k: s.k + c.params.v }) });
  const composed = composedFrom(workbench("c").part(P.grammar("p").param("v", { value: 1 })).show("state"));
  const options = { runtimes: [P.runtime] };
  const run = createRun(composed, options);
  run.runUntil(0.5);
  run.inputNow(param(5));
  run.runUntil(1);
  const record = run.composed.parts.find((p) => p.name === "p").record;
  run.inputNow({ kind: "rebuild", part: "p", record: { ...record, size: 13 }, unset: ["v"] });
  run.runUntil(2);
  assert.equal(run.params("p").v, 5, "the rebuild failed, so v is still set");
  const was = run.state("p").k;
  run.rewind(0.25, { keepLater: true });
  run.runUntil(run.later);
  assert.equal(run.params("p").v, 5);
  assert.equal(run.state("p").k, was);
  replays(composed, options, run);
});

/** A seeded number in [0, 1). */
const seeded = (seed) => () => (seed = (seed * 48271) % 2147483647) / 2147483647;

/** A walk of scrubs, plays, drops and inputs on a run, replaying its record after every call. */
function walk(seed, kind) {
  const rnd = seeded(seed);
  const { composed, options } = kind === "wired" ? wired() : kind === "none" ? scene({ demand: true }, { clockNone: true }) : scene(kind === "frame" ? { frame: true } : { tick: 1 / 8 });
  const run = createRun(composed, { ...options, frames: kind === "frame" || kind === "none" ? "display" : "nominal" });
  const driver = createDriver(run);
  const pick = () => (kind === "wired" ? { kind: "param", part: "b", name: "other", value: Math.floor(rnd() * 9) } : rnd() < 0.5 ? param(Math.floor(rnd() * 9)) : inp(Math.floor(rnd() * 9)));
  const said = [];
  const ops = {
    frame: () => { for (let i = 0, n = 1 + rnd() * 20; i < n; i++) driver.frame(1 / 60); },
    now: () => { run.dropLater(); run.inputNow(pick()); },
    ahead: () => { run.dropLater(); run.input(pick()); },
    until: () => run.runUntil(run.seconds + rnd() * (kind === "none" ? 0.004 : 0.6)),
    step: () => (kind === "none" || kind === "frame" ? driver.step() : run.step()),
    back: () => run.rewind(run.seconds * rnd(), { keepLater: true }),
    ask: () => run.refusal(pick()),
  };
  const names = Object.keys(ops);
  const check = () => {
    const r = replay(composed, options, JSON.parse(JSON.stringify(run.record())));
    assert.equal(r.ok, true, `seed ${seed} ${kind}: ${said.join(" ")}: ${JSON.stringify(r.diagnostics)}`);
    if (run.later) assert.ok(toNumber(run.later) > run.seconds);
  };
  for (let i = 0; i < 40; i++) {
    const name = names[Math.floor(rnd() * names.length)];
    said.push(name);
    driver.resume();
    ops[name]();
    check();
  }
  // from where the walk ended, a scrub back and forward again gives the same run
  if (run.later) run.runUntil(run.later);
  const was = { hashes: run.hashes.slice(), T: qText(run.T) };
  run.rewind(run.seconds / 3, { keepLater: true });
  if (run.later) run.runUntil(run.later);
  assert.deepEqual({ hashes: run.hashes, T: qText(run.T) }, was, `seed ${seed} ${kind}: ${said.join(" ")}`);
  check();
}

for (const kind of ["tick", "frame", "none", "wired"]) {
  test(`a seeded walk of scrubs, plays, drops and inputs replays after every call (${kind})`, () => {
    for (let seed = 1; seed <= 6; seed++) walk(seed * 7 + 1, kind);
  });
}

test("an input logged ahead of the run's T is held with the history, and waits again once the history is played", () => {
  const { composed, options } = scene();
  const run = createRun(composed, options);
  run.runUntil(1);
  run.input({ ...param(5), T: 1.1 });
  run.rewind(0.5, { keepLater: true });
  assert.equal(toNumber(run.later), 1);
  assert.equal(run.log.inputs.length, 0);
  run.runUntil(1);
  assert.equal(run.later, null);
  assert.equal(run.log.inputs.length, 1);
  assert.equal(run.params("p").v, 1);
  run.runUntil(1.5);
  assert.equal(run.params("p").v, 5);
  replays(composed, options, run);
});

test("run.takes says whether the run would put an input in force, and changes nothing", () => {
  const P = tiny("p", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 8 }), init: (r) => { if (r.size === 13) throw new Error("no"); return { k: 0 }; }, step: (s) => s });
  const composed = composedFrom(workbench("c").part(P.grammar("p").param("v", { value: 1 })).show("state"));
  const run = createRun(composed, { runtimes: [P.runtime] });
  run.runUntil(0.5);
  run.inputNow(param(5));
  run.runUntil(1);
  run.rewind(0.5, { keepLater: true });
  const record = run.composed.parts[0].record;
  const was = sig(run);
  assert.equal(run.takes({ kind: "rebuild", part: "p", record: { ...record, size: 3 } }), true);
  assert.equal(run.takes({ kind: "rebuild", part: "p", record: { ...record, size: 13 } }), false);
  assert.equal(run.takes({ kind: "rebuild", part: "nope", record }), false);
  assert.equal(run.takes(param(2)), true);
  assert.equal(run.takes(param("x")), false);
  assert.equal(sig(run), was);
  assert.equal(toNumber(run.later), 1);
});

test("run.addLater puts an input at the end of the later history: it plays there and goes with a drop", () => {
  const { composed, options, run } = played();
  assert.equal(run.addLater(inp(1)), false, "with no history there is nothing to add to");
  run.rewind(0.75, { keepLater: true });
  assert.equal(run.addLater(inp(1)), true);
  assert.equal(run.log.inputs.length, 2, "held, not logged");
  assert.equal(toNumber(run.later), 2);
  run.runUntil(run.later);
  assert.deepEqual(run.log.inputs.at(-1).value, { n: 1 });
  assert.equal(run.log.inputs.at(-1).T, "2");
  replays(composed, options, run);
  const other = played().run;
  other.rewind(0.75, { keepLater: true });
  other.addLater(inp(1));
  other.dropLater();
  other.runUntil(3);
  assert.equal(other.log.inputs.length, 2);
});

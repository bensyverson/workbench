// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Shared by test/stamp-order.test.js and prerelease/stamp-order.prerelease.js (no test here): a seeded walk of a
// dimmer, a sensor whose reading a param wire carries into a lamp's `level`. Each part's clock (tick, finer tick,
// frame or demand) is its record's, which rebuilds change; the lamp's step reads the wired param; a record sent to the
// lamp can stop it; and a build-time param (`mode`) can restart it on another clock. Headless, or a display run with
// frames logged by the walk. After every call the record, through JSON, replays to the same instants, hashes, build
// events, notes, params and state.
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { compose } from "../../compose/index.js";
import { cmp, parseQ, toNumber } from "../../define/rational.js";
import { toQ } from "../seconds.js";
import { tiny } from "./helpers.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const PARTS = ["sensor", "lamp"];
/** A record's clock by its size (its tens digit apart, so two records can share a clock and differ in key). */
const CLOCKS = [{ tick: 1 / 10 }, { tick: 1 / 200 }, { demand: true }, { frame: true }];
const clockOfSize = (record) => CLOCKS[record.size % 10];
const SIZES = [0, 1, 2, 3, 10, 11, 12, 13];

/** A small seeded stream (mulberry32), so a failing case is named by its seed. @param {number} seed */
function stream(seed) {
  let a = seed >>> 0;
  const next = () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  return { next, pick: (list) => list[Math.floor(next() * list.length)] };
}

function dimmer(display) {
  const S = tiny("dimsensor", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } }, in: {} } },
    { clock: clockOfSize, init: (r) => ({ n: r.size }), step: (s) => ({ n: (s.n + 1) % 90 }) });
  const L = tiny("dimlamp", { state: { seen: "f64" }, inputs: false, ports: { out: {}, in: { e: { seam: "Event<{ n: f64 }>" } } }, slots: { param: PARAM } }, {
    clock: clockOfSize,
    init: (r) => ({ seen: r.size }),
    step: (s, ctx) => {
      if (ctx.inputs.e.some((x) => x.n < 0)) throw new Error("a negative record stops the lamp");
      return { seen: (s.seen * 31 + ctx.params.level + 97 * ctx.params.gain + ctx.inputs.e.length) % 1000003 };
    },
    events: { in: { e: 64 } },
  });
  const program = ($) => L.grammar("lamp").param("level", { value: 0, min: 0, max: 99 }).param("mode", { value: 0, min: 0, max: 13 }).param("gain", { value: 1, min: 0, max: 9 }).size($.mode);
  const sensorAt = (size) => S.grammar("sensor").size(size);
  const lampAt = (mode) => runProgram(program, { values: { level: 0, mode, gain: 1 } }).record;
  const runtimes = [S.runtime, L.runtime];
  const sensor = sensorAt(0), lamp = program({ level: 0, mode: 0, gain: 1 });
  const composed = compose("dimmer").part(sensor).part(lamp).wire(sensor.out.v, lamp.param.level).build({ runtimes });
  const build = (_part, values) => lampAt(values.mode);
  const records = { sensor: (size) => sensorAt(size).build(), lamp: lampAt };
  return { composed, records, options: { runtimes, build, checkpointEvery: 0.05, dev: false, ...(display ? { frames: "display", catchUp: 0.1 } : {}) } };
}

/** Checks that the run's record, through JSON, replays to what the run holds (replay() does not compare params). */
export function assertReplays(g, live, where, parts = PARTS) {
  if (!live.hashes.length) return;
  const r = replay(g.composed, g.options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, `${where}: ${r.diagnostics[0]?.message}`);
  assert.deepEqual(r.run.hashes, live.hashes, `${where}: the replay's instants`);
  assert.deepEqual(r.run.builds, live.builds, `${where}: the replay's build events`);
  assert.deepEqual(r.run.diagnostics, live.diagnostics, `${where}: the replay's notes`);
  for (const p of parts) {
    assert.deepEqual(r.run.params(p), live.params(p), `${where}: the replay's params of ${p}`);
    assert.deepEqual(r.run.state(p), live.state(p), `${where}: the replay's state of ${p}`);
  }
}

/**
 * One seeded walk of `steps` calls. @param {number} seed @param {number} steps @param {boolean} [display]  a display run
 * @returns {{ sameStamp: number, demandOnly: number, wired: number }}  how often the walk logged an input at the stamp
 * of the input before it, left no clocked part running, and ended with this many wire inputs in its log
 */
export function stampWalk(seed, steps, display = false) {
  const g = dimmer(display);
  const rnd = stream(seed);
  const live = createRun(g.composed, g.options);
  const counts = { sameStamp: 0, demandOnly: 0, wired: 0 };
  /** The stamp last used ahead of the run, so a later call can share it. */
  let lastAhead = null;
  const entry = () => {
    const kind = rnd.pick(["sensor", "sensor", "lamp", "lamp", "mode", "gain", "gain", "in", "in", "stop"]);
    if (kind === "sensor") return { kind: "rebuild", part: "sensor", record: g.records.sensor(rnd.pick(SIZES)) };
    if (kind === "lamp") return { kind: "rebuild", part: "lamp", record: g.records.lamp(rnd.pick(SIZES)) };
    if (kind === "mode") return { kind: "param", part: "lamp", name: "mode", value: rnd.pick(SIZES) };
    if (kind === "gain") return { kind: "param", part: "lamp", name: "gain", value: Math.floor(rnd.next() * 10) };
    return { kind: "in", part: "lamp", name: "e", value: { n: kind === "stop" ? -1 : 1 } };
  };
  // an input at or before the last instant run, or before one applied, is refused with a plain Error
  const tolerate = (f) => { try { return f(); } catch (x) { if (!(x instanceof RunError) && !/^an input stamped/.test(x.message)) throw x; return null; } };
  const note = (sent) => { if (sent && live.log.inputs.filter((e) => !e.wire && cmp(parseQ(e.T), sent.T) === 0).length > 1) counts.sameStamp++; };
  for (let k = 0; k < steps; k++) {
    const op = rnd.pick(["run", "run", "step", "now", "now", "now", "now", "ahead", "ahead", "ahead", "rewind", ...(display ? ["frame", "frame", "frame"] : [])]);
    const now = toNumber(live.T);
    if (op === "run") live.runUntil(Math.round((now + rnd.pick([0.001, 0.0035, 0.011, 0.05, 0.1])) * 10000) / 10000);
    else if (op === "step") live.step();
    else if (op === "now") note(tolerate(() => live.inputNow(entry())));
    else if (op === "ahead") {
      let T = lastAhead !== null && lastAhead > now && rnd.next() < 0.5 ? lastAhead : Math.round((now + rnd.pick([0.001, 0.004, 0.005, 0.013, 0.1])) * 1000) / 1000;
      const last = live.hashes.at(-1);
      if (!last || cmp(toQ(T), parseQ(last.T)) > 0) { lastAhead = T; note(tolerate(() => live.input({ ...entry(), T }))); }
    } else if (op === "frame") {
      const T = lastAhead !== null && lastAhead > now && rnd.next() < 0.5 ? lastAhead : Math.round((now + rnd.pick([0.001, 0.004, 0.017])) * 1000) / 1000;
      lastAhead = T;
      tolerate(() => live.input({ kind: "frame", T }));
    } else if (now > 0) live.rewind(Math.round(now * rnd.next() * 1000) / 1000);
    if (live.nextInstant() === null) counts.demandOnly++;
    assertReplays(g, live, `seed ${seed} call ${k} (${op})`);
  }
  counts.wired = live.log.inputs.filter((e) => e.wire).length;
  return counts;
}

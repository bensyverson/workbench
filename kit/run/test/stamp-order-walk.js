// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Shared by test/stamp-order.test.js and prerelease/stamp-order.prerelease.js (no test here): a seeded walk of a
// dimmer, a sensor whose reading a param wire carries into a lamp's `level`. Each part's clock (tick, finer tick,
// frame or demand) is its record's, which rebuilds change; the lamp's step reads the wired param; a record sent to the
// lamp can stop it; and a build-time param (`mode`) can restart it on another clock. With `moded`, a second wire,
// listed first, carries the sensor into `mode`, and the lamp does not build with some modes at some levels, so whether
// one wire's value is refused depends on what the other sets. Headless, or a display run with frames logged by the
// walk. After every call the record, through JSON, replays to the same log, instants, hashes, build events, notes,
// params and state, and a rewind stands where a straight run of the log does.
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { cmp, parseQ, toNumber } from "../../define/rational.js";
import { toQ } from "../seconds.js";
import { tiny, composedFrom } from "./helpers.js";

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

function dimmer(display, moded) {
  const modeAt = (n) => SIZES[Math.floor(n / 3) % SIZES.length];
  const S = tiny("dimsensor", { state: { n: "f64", m: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" }, w: { seam: "f64", from: "m" } }, in: {} } },
    { clock: clockOfSize, init: (r) => ({ n: r.size, m: modeAt(r.size) }), step: (s) => ({ n: (s.n + 1) % 90, m: modeAt((s.n + 1) % 90) }) });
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
  const build = (_part, values) => {
    if (moded && values.mode % 10 === 1 && values.level % 4 >= 2) throw new Error(`mode ${values.mode} does not build at level ${values.level}`);
    return lampAt(values.mode);
  };
  let glue = workbench("dimmer").part(sensor).part(lamp);
  if (moded) glue = glue.wire(sensor.out.w, lamp.param.mode);
  const built = composedFrom(glue.wire(sensor.out.v, lamp.param.level).show("state"));
  // a record from lampAt names what its build read, so the wire into `mode` is a build-time edit from the start
  const composed = moded ? { ...built, parts: built.parts.map((p) => (p.name === "lamp" ? { ...p, record: lampAt(0) } : p)) } : built;
  const records = { sensor: (size) => sensorAt(size).build(), lamp: lampAt };
  return { composed, records, options: { runtimes, build, checkpointEvery: 0.05, dev: false, ...(display ? { frames: "display", catchUp: 0.1 } : {}) } };
}

/** Checks that the run's record, through JSON, replays to what the run holds (replay() does not compare params). */
export function assertReplays(g, live, where, parts = PARTS) {
  if (!live.hashes.length) return;
  const r = replay(g.composed, g.options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, `${where}: ${r.diagnostics[0]?.message}`);
  assert.deepEqual(r.run.log, live.log, `${where}: the replay's log`);
  assert.deepEqual(r.run.hashes, live.hashes, `${where}: the replay's instants`);
  assert.deepEqual(r.run.builds, live.builds, `${where}: the replay's build events`);
  assert.deepEqual(r.run.diagnostics, live.diagnostics, `${where}: the replay's notes`);
  for (const p of parts) {
    assert.deepEqual(r.run.params(p), live.params(p), `${where}: the replay's params of ${p}`);
    assert.deepEqual(r.run.state(p), live.state(p), `${where}: the replay's state of ${p}`);
  }
}

/** Rewinds the run to `t` and checks that it stands where a straight run of its log before the rewind does. */
function rewindAsStraight(g, live, t, where) {
  const { log } = JSON.parse(JSON.stringify(live.record()));
  live.rewind(t);
  const straight = createRun(g.composed, { ...g.options, frames: log.header.frames, inputs: log.inputs });
  straight.advance(t);
  const view = (r) => ({ hashes: r.hashes, builds: r.builds, notes: r.diagnostics, parts: PARTS.map((p) => [r.state(p), r.params(p)]) });
  assert.deepEqual(view(live), view(straight), `${where}: rewind to ${t}`);
}

/**
 * One seeded walk of `steps` calls. @param {number} seed @param {number} steps @param {boolean} [display]  a display run
 * @param {boolean} [moded]  with the wire into the build-time `mode`
 * @returns {{ sameStamp: number, demandOnly: number, wired: number, refused: number }}  how often the walk logged an
 * input at the stamp of the input before it and left no clocked part running, and, at its end, the wire inputs in its
 * log and the wire values it noted as not building
 */
export function stampWalk(seed, steps, display = false, moded = false) {
  const g = dimmer(display, moded);
  const rnd = stream(seed);
  const live = createRun(g.composed, g.options);
  const counts = { sameStamp: 0, demandOnly: 0, wired: 0, refused: 0 };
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
    } else if (now > 0) rewindAsStraight(g, live, Math.round(now * rnd.next() * 1000) / 1000, `seed ${seed} call ${k}`);
    if (live.nextInstant() === null) counts.demandOnly++;
    assertReplays(g, live, `seed ${seed} call ${k} (${op})`);
  }
  counts.wired = live.log.inputs.filter((e) => e.wire).length;
  counts.refused = live.diagnostics.filter((d) => d.code === "N017" && d.message.includes("so the wire does not set it")).length;
  return counts;
}

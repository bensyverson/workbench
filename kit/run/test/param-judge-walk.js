// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Shared by test/param-judge-sweep.test.js and prerelease/param-judge.prerelease.js (no test here): a seeded walk of a
// greenhouse (a sensor whose reading a param wire carries into a vent's `level`; the vent's `bore` is read at build
// time, and whether it builds depends on the level too) through run calls in random order. Two oracles, both the
// log's: an edit the live run refuses as it is logged must be one a run restarted from that log with the edit in it
// does not apply either, and an input put in force at once that the run takes and then notes as not applied must have
// had a param or rebuild input of the vent waiting before it. After every call the log replays to the same hashes,
// build events, diagnostics, params and state.
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { cmp, parseQ, qText, toNumber } from "../../define/rational.js";
import { afterMs } from "../log.js";
import { toQ } from "../seconds.js";
import { tiny, composedFrom } from "./helpers.js";

export const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };

/** A small seeded stream (mulberry32), so a failing case is named by its seed. @param {number} seed */
function stream(seed) {
  let a = seed >>> 0;
  const next = () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  return { next, pick: (list) => list[Math.floor(next() * list.length)] };
}

/**
 * The greenhouse. `sensor.out.v` cycles 0..6, one a step, and is wired to `vent.param.level`. The vent's `bore` is
 * read at build time (its size is ten times it), `gain` at run time. The host's build refuses a bore whose sum with
 * the level is a multiple of 4, and a bore of 7 always; a bore of 6.5 builds a record whose init throws. As "alone"
 * the two tick with no wire between them, so nothing but an input changes what the vent builds under.
 * @param {"tick" | "frame" | "alone"} clock
 */
export function greenhouse(clock) {
  const kind = clock === "frame" ? { frame: true } : { tick: 1 / 10 };
  const S = tiny(`sensor${clock}`, { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => kind, init: () => ({ n: 0 }), step: (s) => ({ n: (s.n + 1) % 7 }) });
  const V = tiny(`vent${clock}`, { state: { built: "f64", t: "f64", got: "f64" }, inputs: false, ports: { out: {}, in: { e: { seam: "Event<{ n: f64 }>" } } }, slots: { param: PARAM } }, {
    clock: () => kind,
    init: (r) => { if (r.size === 65) throw new Error("a bore of 6.5 does not start"); return { built: r.size ?? -1, t: 0, got: 0 }; },
    step: (s, ctx) => ({ built: s.built, t: s.t + ctx.params.gain, got: s.got + ctx.inputs.e.length }),
    events: { in: { e: 64 } },
  });
  const program = ($) => V.grammar("vent").param("level", { value: 0, min: 0, max: 6 }).param("bore", { value: 1, min: 1, max: 9 }).param("gain", { value: 1, min: 0, max: 4 }).size($.bore * 10);
  const sensor = S.grammar("sensor"), vent = program({ level: 0, bore: 1, gain: 1 });
  const runtimes = [S.runtime, V.runtime];
  const parted = workbench("greenhouse").part(sensor).part(vent);
  const composed0 = composedFrom((clock === "alone" ? parted : parted.wire(sensor.out.v, vent.param.level)).show("state"));
  const build = (_part, values) => {
    if (values.bore === 7) throw new Error("a bore of 7 is never built");
    if ((values.bore + values.level) % 4 === 0) throw new Error(`bore ${values.bore} does not build at level ${values.level}`);
    return runProgram(program, { values }).record;
  };
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "vent" ? { ...p, record: build("vent", { level: 0, bore: 1, gain: 1 }) } : p)) };
  // a record a rebuild input carries: the vent with a wider gain, which the host's build does not give
  const wider = runProgram(($) => V.grammar("vent").param("level", { value: 0, min: 0, max: 6 }).param("bore", { value: 1, min: 1, max: 9 }).param("gain", { value: 1, min: 0, max: 8 }).size($.bore * 10 + 1), { values: {} }).record;
  return { composed, wider, options: { runtimes, build, checkpointEvery: 0.1, dev: false, ...(clock === "frame" ? { frames: "display", catchUp: 0.1 } : {}) } };
}

const lastT = (run) => (run.hashes.length ? parseQ(run.hashes.at(-1).T) : null);
/** Where inputNow stamps its input. */
const stampNow = (run) => { const l = lastT(run); return l && cmp(run.T, l) <= 0 ? afterMs(run.T) : run.T; };
/** The notes that the edit of `bore` to `value` at `T` was not applied. */
const noted = (run, T, value, from = 0) => run.diagnostics.slice(from).filter((d) => d.code === "N017" && d.T === T && d.part === "vent" && d.message.includes(`with ${JSON.stringify(value)}:`) && /not applied/.test(d.message));

/**
 * Sends a build-time edit and checks the live run's answer against a run restarted from its log with the edit in it.
 * @returns {"refused" | "taken"}
 */
function sendEdit(g, live, entry, how, where) {
  const before = live.log.inputs;
  const stamp = how === "inputNow" ? stampNow(live) : toQ(entry.T);
  const T = qText(stamp);
  // lenient: one logged at or after the last instant and by the stamp may still wait in the log
  const l = lastT(live);
  const waiting = before.some((e) => e.part === "vent" && (e.kind === "param" || e.kind === "rebuild") && cmp(parseQ(e.T), stamp) <= 0 && (!l || cmp(parseQ(e.T), l) >= 0));
  const was = live.params("vent");
  const said = live.refusal(entry);
  const dBefore = live.diagnostics.length;
  let thrown = null;
  try { live[how](entry); } catch (x) { if (!(x instanceof RunError)) throw x; thrown = x; }
  assert.equal(thrown?.message ?? null, said?.message ?? null, `${where}: run.refusal and the call agree`);
  if (thrown) {
    assert.equal(thrown.diagnostics[0].code, "N017", where);
    assert.deepEqual(live.log.inputs, before, `${where}: a refused input is not logged`);
    // the log's own answer: a run restarted from it, with the edit at its stamp, does not apply it either
    let other = null;
    try { other = createRun(g.composed, { ...g.options, inputs: [...before, { ...entry, T }] }); } catch (x) { if (!(x instanceof RunError)) throw x; assert.equal(x.diagnostics[0].code, "N017", where); }
    if (other) {
      const to = cmp(live.T, stamp) > 0 ? live.T : stamp;
      other.advance(to);
      // what the log without the edit notes at that stamp: an identical edit already waiting there is not this one
      const without = createRun(g.composed, { ...g.options, inputs: before });
      without.advance(to);
      assert.equal(noted(other, T, entry.value).length, noted(without, T, entry.value).length + 1, `${where}: the edit was refused as it was logged (${thrown.message}), and a run restarted from the log with it at ${T} applies it: params ${JSON.stringify(other.params("vent"))}`);
    }
    return "refused";
  }
  if (how === "inputNow") {
    const notApplied = noted(live, T, entry.value, dBefore).length > 0;
    // put in force at once and then noted as not applied: only behind a param or rebuild input of the vent
    if (notApplied) assert.equal(waiting, true, `${where}: an edit put in force at once was taken and then not applied, with nothing of the vent's logged before it`);
    // no value is in $ under a build made without it
    if (notApplied) assert.equal(waiting ? was.bore : live.params("vent").bore, was.bore, `${where}: not applied, so not set`);
    else assert.deepEqual([live.params("vent").bore, live.state("vent").built], [entry.value, entry.value * 10], `${where}: applied, so built`);
  }
  return "taken";
}

/** After any call: the log replays to what the live run holds. */
function replays(g, live, where, stepped) {
  // a record with no instant in it replays to the instant at 0, which the live run has yet to make
  if (!live.hashes.length) return;
  const r = replay(g.composed, g.options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, `${where}: ${JSON.stringify(r.diagnostics)}`);
  // a step leaves the inputs stamped at its instant (a param wire's) in the log, and a replay applies them
  if (stepped) return;
  assert.deepEqual(r.run.diagnostics, live.diagnostics, `${where}: the replay's diagnostics`);
  assert.deepEqual(r.run.params("vent"), live.params("vent"), `${where}: the replay's params`);
  assert.deepEqual(r.run.state("vent"), live.state("vent"), `${where}: the replay's state`);
}

/**
 * One seeded walk of `steps` calls; a failure names its clock, seed and call. `trace`, when given, gets a line per call.
 * @param {"tick" | "frame" | "alone"} clock @param {number} seed @param {number} steps @param {number[]} [bores] @param {string[] | null} [trace]
 * @returns {{ refused: number, taken: number }}  how many edits the run refused as they were logged, and took
 */
export function walk(clock, seed, steps, bores = [1, 2, 3, 4, 5, 6, 6.5, 7, 8], trace = null) {
  const g = greenhouse(clock);
  const rnd = stream(seed);
  const live = createRun(g.composed, g.options);
  const counts = { refused: 0, taken: 0 };
  // whether inputs a step left in the log may still wait there: until a call that moves the run applies them
  let stepped = false;
  for (let k = 0; k < steps; k++) {
    const where = `${clock} seed ${seed} call ${k}`;
    const op = rnd.pick(["run", "run", "step", "editNow", "editNow", "editAt", "editAt", "gainNow", "gainAt", "in", "rebuild", "frame", "rewind"]);
    const now = toNumber(live.T), logged = live.log.inputs.length;
    const ahead = () => Math.round((now + rnd.pick([0.001, 0.004, 0.02, 0.05, 0.13, 0.31])) * 1000) / 1000;
    const after = (T) => { const l = lastT(live); return !l || cmp(toQ(T), l) > 0; };
    const bore = () => rnd.pick(bores);
    if (op === "run") live.runUntil(Math.round((now + rnd.pick([0.003, 0.017, 0.05, 0.1, 0.23])) * 1000) / 1000);
    else if (op === "step") live.step();
    else if (op === "editNow") counts[sendEdit(g, live, { kind: "param", part: "vent", name: "bore", value: bore() }, "inputNow", where)]++;
    else if (op === "editAt") { const T = ahead(); if (after(T)) counts[sendEdit(g, live, { kind: "param", part: "vent", name: "bore", value: bore(), T }, "input", where)]++; }
    else if (op === "gainNow") live.inputNow({ kind: "param", part: "vent", name: "gain", value: rnd.pick([0, 1, 2, 3]) });
    else if (op === "gainAt") { const T = ahead(); if (after(T)) live.input({ kind: "param", part: "vent", name: "gain", value: rnd.pick([0, 1, 2, 3]), T }); }
    else if (op === "in") { const T = ahead(); if (after(T)) live.input({ kind: "in", part: "vent", name: "e", value: { n: k }, T }); }
    else if (op === "rebuild") { const T = ahead(); if (after(T)) live.input({ kind: "rebuild", part: "vent", record: rnd.pick([g.wider, g.composed.parts.find((p) => p.name === "vent").record]), T }); }
    else if (op === "frame") { const T = ahead(); if (clock === "frame" && after(T) && cmp(toQ(T), live.T) > 0) live.input({ kind: "frame", T }); }
    else if (op === "rewind" && now > 0) live.rewind(Math.round(now * rnd.next() * 1000) / 1000);
    trace?.push(`${k} ${op}: T ${qText(live.T)}, last ${live.hashes.at(-1)?.T}, params ${JSON.stringify(live.params("vent"))}, log ${live.log.inputs.filter((e) => e.kind !== "frame").slice(-4).map((e) => `${e.kind}${e.wire ? "(wire)" : ""} ${e.name ?? ""}=${JSON.stringify(e.value)}@${e.T}`).join("; ")}, notes ${live.diagnostics.map((d) => `${d.code}@${d.T}`).join(",")}`);
    if (op === "step") stepped = true;
    else if (op === "run" || op === "gainNow" || (op === "rewind" && now > 0) || (op === "editNow" && live.log.inputs.length > logged)) stepped = false;
    replays(g, live, where, stepped);
  }
  return counts;
}

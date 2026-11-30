// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The run reads its clock source from the composed record's `clock` (kit/workbench's clock.js; the view contract draft,
// "Clocks") and infers nothing: "display" is a run a display's frames may drive, "none" one that steps only when an
// input arrives, where no frame is ever logged and the real-time driver moves nothing. A record with no clock is one
// the workbench check would not have built (N007); a part that must tick in a run with no clock is N016. The serve-beyond
// case is a timeless workbench of a lens and a camera, two packages with nothing to animate.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, createDriver, replay, RunError, RUN_CODES } from "../index.js";
import { workbench, CLOCKS } from "../../workbench/index.js";
import { name, data, defineRuntime } from "../../define/index.js";
import { tiny, ticker, composedFrom } from "./helpers.js";

const D = { demand: true };
const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const Ts = (run) => run.hashes.map((h) => h.T);
const codesOf = (fn) => { try { fn(); } catch (e) { assert.ok(e instanceof RunError, String(e)); return e.diagnostics; } return []; };

/** A lens (its focal length a param) and a camera that reads it. The lens ticks when its size is above 100. */
function bench(clock, lensClock = (r) => ((r.size ?? 0) > 100 ? { tick: 1 / 30 } : D)) {
  const L = tiny("lens", { state: { f: "f64", n: "f64" }, inputs: false, slots: { param: PARAM }, ports: { out: { f: { seam: "f64", from: "f" } } } },
    { clock: lensClock, init: () => ({ f: 50, n: 0 }), step: (s, c) => ({ f: c.params.focal, n: s.n + 1 }) });
  const C = tiny("camera", { state: { f: "f64", n: "f64" }, ports: { in: { f: { seam: "f64", default: 0 } } } }, { clock: () => D, init: () => ({ f: 0, n: 0 }), step: (s, c) => ({ f: c.inputs.f, n: s.n + 1 }) });
  const mk = (size) => L.grammar("lens").size(size).param("focal", { value: 50, min: 1, max: 500 });
  const lens = mk(35), camera = C.grammar("camera");
  let c = workbench("still").part(lens).part(camera).wire(lens.out.f, camera.in.f);
  if (clock !== undefined) c = c.clock(clock);
  const runtimes = [L.runtime, C.runtime];
  // the check reads the runtime registered last, so a quiet lens is registered while the record is built, and a
  // contradiction reaches the run (the check's S123 would stop it first)
  defineRuntime(L.grammar, { clock: () => D, init: L.runtime.init, step: L.runtime.step });
  const composed = composedFrom(c.show("state"));
  return { composed, runtimes, mk, make: (o = {}) => createRun(composed, { runtimes, ...o }) };
}
const focal = (value, T) => ({ kind: "param", part: "lens", name: "focal", value, ...(T === undefined ? {} : { T }) });

test("run.clock is the composed record's: display for a glue that declares none, none for the Lens-plus-camera glue", () => {
  assert.equal(bench().make().clock, CLOCKS.display);
  assert.equal(bench("display").make().clock, CLOCKS.display);
  assert.equal(bench("none").make().clock, CLOCKS.none);
});

test("N007: a composed record with no clock, or one that is no clock source, is not one the workbench check built", () => {
  const b = bench();
  for (const clock of [undefined, "audio", "frames", null, 60]) {
    const { clock: _, ...rest } = b.composed;
    const ds = codesOf(() => createRun(clock === undefined ? rest : { ...rest, clock }, { runtimes: b.runtimes }));
    assert.deepEqual(ds.map((d) => d.code), ["N007"], JSON.stringify(clock));
    assert.match(ds[0].message, /clock/);
    assert.match(ds[0].message, /"display" or "none"/);
  }
  assert.doesNotThrow(() => b.make(), "the record as composed runs");
});

test("N016: a run with no clock refuses a part that must tick, naming it and its clock; the same parts run on display", () => {
  const ticking = bench("none", () => ({ tick: 1 / 30 }));
  const ds = codesOf(() => ticking.make());
  assert.deepEqual(ds.map((d) => d.code), ["N016"]);
  assert.match(ds[0].message, /part 'lens' \(lens\)/);
  assert.match(ds[0].message, /1\/30/);
  assert.match(ds[0].message, /\.clock\("display"\)/);
  const framed = bench("none", () => ({ frame: true }));
  assert.deepEqual(codesOf(() => framed.make()).map((d) => d.code), ["N016"]);
  assert.doesNotThrow(() => bench("display", () => ({ tick: 1 / 30 })).make());
  assert.doesNotThrow(() => bench(undefined, () => ({ frame: true })).make());
});

test("a run with no clock steps once at 0 and then only when an input arrives, and never logs a frame, whatever `frames` says", () => {
  for (const frames of [undefined, "nominal", "display"]) {
    const b = bench("none");
    const run = b.make(frames ? { frames } : {});
    run.runUntil(2);
    assert.deepEqual(Ts(run), ["0"], `frames ${frames}`);
    assert.deepEqual(run.log.inputs, [], "no frame is logged: nothing drives this run but its inputs");
    const e = run.inputNow(focal(85));
    assert.deepEqual(Ts(run), ["0", "2"], "the input made the instant, at its own stamp: the T the run had reached");
    assert.deepEqual([e.T.n, e.T.d], [2, 1]);
    assert.deepEqual([run.state("lens").f, run.state("camera").f], [85, 85], "and both parts stepped at it, in wire order");
    run.runUntil(10);
    assert.deepEqual(run.log.inputs.map((i) => i.kind), ["param"]);
    assert.equal(run.hashes.length, 2, "ten seconds later, nothing more has stepped");
  }
});

test("the real-time driver moves a run with no clock nowhere: frame() logs nothing and T stands; step() still runs what is due", () => {
  const b = bench("none");
  const run = b.make({ frames: "display" });
  const driver = createDriver(run);
  assert.equal(driver.step()?.T, "0", "the instant at 0");
  for (let i = 0; i < 5; i++) assert.equal(driver.frame(1 / 60), null);
  assert.equal(run.seconds, 0);
  assert.deepEqual(run.log.inputs, []);
  assert.equal(driver.step(), null, "nothing is due until an input comes");
  // a display run of the same parts is driven as before
  const d = bench("display");
  const shown = d.make({ frames: "display" });
  const drive = createDriver(shown);
  drive.frame(1 / 60); drive.frame(1 / 60);
  assert.ok(shown.seconds > 0);
  assert.ok(shown.log.inputs.some((i) => i.kind === "frame"));
});

test("with no clock, the driver's frame() runs what is due at the run's own T and moves nothing: the instant at 0 at the first frame, an input stamped at T", () => {
  const b = bench("none");
  const run = b.make({ frames: "display" });
  const driver = createDriver(run);
  assert.equal(driver.frame(1 / 60), null);
  assert.deepEqual(Ts(run), ["0"], "the instant at 0 (issue EVZck1): a page shows its first state at load, not after the first input");
  assert.equal(driver.frame(1 / 60), null);
  assert.deepEqual(Ts(run), ["0"], "made once");
  assert.equal(run.seconds, 0);
  assert.equal(run.jumps, 0, "T did not move");
  assert.deepEqual(run.log.inputs, []);
  // paused, its frame runs nothing, not even the instant at 0 (frame() answers null either way, so the log is the test)
  const heldRun = bench("none").make();
  const held = createDriver(heldRun);
  held.pause();
  assert.equal(held.frame(1 / 60), null);
  assert.deepEqual(Ts(heldRun), [], "a paused frame ran no instant");
  assert.equal(heldRun.hashes.length, 0);
  held.step();
  assert.deepEqual(Ts(heldRun), ["0"], "a step makes the instant at 0");
  held.resume();
});

test("N016: a frame input to a run with no clock is refused when it is logged, and the run is unchanged", () => {
  const b = bench("none");
  const run = b.make();
  run.runUntil(1);
  const ds = codesOf(() => run.input({ kind: "frame", T: 2 }));
  assert.deepEqual(ds.map((d) => d.code), ["N016"]);
  assert.match(ds[0].message, /frame/);
  assert.deepEqual(run.log.inputs, []);
  assert.deepEqual(codesOf(() => createRun(b.composed, { runtimes: b.runtimes, inputs: [{ kind: "frame", T: 1 }] })).map((d) => d.code), ["N016"], "a log handed to createRun too");
  assert.doesNotThrow(() => bench("display").make().input({ kind: "frame", T: 2 }), "a display run takes one, as before");
});

test("N016: in a run with no clock, a rebuild whose record's clock must tick fails, and the part keeps its build", () => {
  const b = bench("none");
  const run = b.make({ inputs: [{ kind: "rebuild", T: 1, part: "lens", record: b.mk(200).build() }] });
  run.runUntil(3);
  const failed = run.builds.filter((x) => x.ok === false);
  assert.equal(failed.length, 1);
  assert.deepEqual(failed[0].diagnostics.map((d) => d.code), ["N016"]);
  assert.match(failed[0].diagnostics[0].message, /part 'lens'/);
  assert.deepEqual(Ts(run), ["0", "1"], "the input made its instant, as any input does, and the part did not start ticking");
  // the same rebuild in a display run takes, and the part ticks
  const d = bench("display");
  const shown = d.make({ inputs: [{ kind: "rebuild", T: 1, part: "lens", record: d.mk(200).build() }] });
  shown.runUntil(1.1);
  assert.equal(shown.builds.filter((x) => x.ok === false).length, 0);
  assert.ok(Ts(shown).length > 2);
});

test("a run with no clock replays: the record carries its clock, so the replay logs no frame either", () => {
  const b = bench("none");
  const run = b.make({ frames: "display" });
  run.runUntil(1);
  run.inputNow(focal(24));
  run.inputNow(focal(135));
  const record = JSON.parse(JSON.stringify(run.record()));
  assert.equal(record.log.inputs.some((i) => i.kind === "frame"), false);
  const rp = replay(b.composed, { runtimes: b.runtimes }, record);
  assert.deepEqual(rp.diagnostics, []);
  assert.equal(rp.run.state("camera").f, 135);
});

test("a display run of demand parts is unchanged: runUntil on frames \"display\" still logs its frames", () => {
  const b = bench();
  const run = b.make({ frames: "display" });
  run.runUntil(0.1);
  assert.ok(run.log.inputs.filter((i) => i.kind === "frame").length >= 5);
  const beat = ticker("beat", { tick: 1 / 4 });
  const only = createRun(composedFrom(workbench("mix").part(beat.part).show("state")), { runtimes: [beat.runtime] });
  only.runUntil(0.5);
  assert.deepEqual(Ts(only), ["0", "1/4", "1/2"]);
});

test("N016 is in the table", () => {
  assert.ok(Object.hasOwn(RUN_CODES, "N016"));
});

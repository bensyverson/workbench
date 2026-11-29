// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// A session on living examples (examples/survey: three packages and a glue; its packages' own examples as presets)
// and, for the tile panels' sweeps, on the kiln fixture (test/tiles-fixture.js): frames, pause, step, scrub, param
// edits, a Control's record, keys, and the snapshot the panels read. None is a founding example. No page behind it:
// a canvas context that does nothing and a frame source ticked by hand.

import { test } from "node:test";
import assert from "node:assert/strict";
import { loadWorkbench, loadPreset } from "../load.js";
import { createSession } from "../session.js";
import { fakeContext, frames } from "../../fixtures/bench.js";
import { env, survey, preset, mount, play } from "./examples-fixture.js";
import { kilnPackage } from "./tiles-fixture.js";

const firing = async () => loadPreset({ packages: { kiln: await kilnPackage() }, package: "kiln", example: "examples/firing.js" }, env);
/** The kiln's runs tile, as the panels hand it to a sweep, with these keys over it. */
const runsSpec = (s, over) => {
  const runs = s.snapshot().parts[0].tiles.flatMap((t) => t.body).find((c) => c.kind === "runs");
  assert.ok(runs, "the kiln's UI has a runs tile");
  return { ...runs.spec, ...over };
};
// long enough that a sweep is still running when the test looks: three runs of ten simulated hours
const LONG = 36000;

test("frames advance the run and give the panels a snapshot of every part", async () => {
  const { s, f, seen } = mount(await survey());
  await s.page.ready;
  s.page.unlock();
  s.start();
  play(f, 500);
  assert.ok(s.page.run.seconds > 0.3);
  const snap = seen.at(-1);
  assert.deepEqual(snap.parts.map((p) => p.part), ["ground", "scout", "log"]);
  assert.deepEqual(snap.parts[0].params, { reach: 6 });
  assert.ok(snap.parts[1].traces.some((t) => t.path === "x"), "a trace per number outside a list");
  assert.equal(snap.parts[2].state.left, 5, "the state the panels show is the run's: the tally heard the site over a wire");
  assert.ok(snap.head >= snap.status.seconds);
});

test("pause stops the run, step runs one instant, and the scrubber rewinds and runs forward to the furthest point", async () => {
  const { s, f } = mount(await survey());
  await s.page.ready;
  s.page.unlock();
  s.start();
  play(f, 1000);
  s.pause();
  const at = s.page.run.seconds;
  s.step();
  assert.ok(s.page.run.seconds > at);
  const head = s.snapshot().head;
  s.scrub(head / 2);
  assert.ok(Math.abs(s.page.run.seconds - head / 2) < 0.2, `${s.page.run.seconds}`);
  assert.equal(s.page.driver.paused, true);
  s.scrub(1e9);
  assert.ok(Math.abs(s.page.run.seconds - head) < 0.2);
  assert.match(s.why(), /^why/);
});

test("a param edit and a Control's record are logged inputs; a key no Control declares is not the page's", async () => {
  const a = mount(await preset("site", "examples/scatter.js"));
  a.s.setParam("ground", "reach", 10);
  a.s.page.run.runUntil(2);
  assert.ok(a.s.page.run.log.inputs.some((i) => i.kind === "param" && i.name === "reach" && i.value === 10));
  assert.equal(a.s.snapshot().parts[0].params.reach, 10);
  const m = mount(await preset("rover", "examples/scout.js"));
  // the Control's name is its declaration's, the Event input it plays (declared Controls, 2026-11-27; until then the
  // part's name and the UI's control name derived from its inputs object)
  m.s.control("drive", { up: false, down: false, left: false, right: true });
  assert.ok(m.s.page.run.log.inputs.some((i) => i.kind === "control" && i.part === "page" && i.name === "drive" && i.value.right === true));
  assert.equal(m.s.key({ type: "keydown", code: "KeyP" }), false);
});

test("the snapshot's params are the run's: a rewind to before an edit shows the declared value again (review H1)", async () => {
  const { s, f } = mount(await preset("rover", "examples/scout.js"));
  await s.page.ready;
  s.page.unlock();
  s.start();
  for (let ms = 0; ms <= 1000; ms += 16) f.tick(ms);
  assert.deepEqual(s.setParam("scout", "speed", 10), []);
  for (let ms = 1016; ms <= 2000; ms += 16) f.tick(ms);
  assert.equal(s.snapshot().parts[0].params.speed, 10);
  s.scrub(0.3);
  assert.equal(s.snapshot().parts[0].params.speed, 30, "the rewind dropped the edit, so $ is the declared value");
  assert.deepEqual(s.snapshot().parts[0].params, s.page.run.params("scout"));
});

test("a param edit outside the param's range is refused with N008, never logged, and the page keeps running; one build-time code reads builds the part again (review H2)", async () => {
  const { s, f } = mount(await preset("site", "examples/grid.js"));
  await s.page.ready;
  s.start();
  let ms = 0;
  for (; ms <= 500; ms += 16) f.tick(ms);
  assert.equal(s.page.run.state("ground").samples.length, 8, "two rows of four");
  const logged = s.page.run.log.inputs.length;
  for (const [name, value] of [["rows", 9], ["reach", 500], ["rows", "4"]]) {
    const refused = s.setParam("ground", name, value);
    assert.deepEqual(refused.map((d) => d.code), ["N008"], `${name} = ${value}`);
  }
  assert.equal(s.page.run.log.inputs.length, logged);
  assert.deepEqual(s.setParam("ground", "rows", 4), [], "a value inside the range still applies");
  for (; ms <= 1000; ms += 16) f.tick(ms);
  assert.equal(s.page.status().halted, null);
  assert.equal(s.snapshot().parts[0].params.rows, 4);
  assert.equal(s.page.run.state("ground").samples.length, 16, "the Program read rows as it was built, so the part was built again");
});

test("the panels' snapshot holds a part's tiles, by id", async () => {
  const { s } = mount(await firing());
  assert.deepEqual(s.snapshot().parts[0].tiles.map((t) => t.id), ["health", "sweep"]);
});

test("a sweep runs asynchronously, keyed by part and component id, with its progress; a rerun cancels the one before (review M3, M4.6)", async () => {
  const { s } = mount(await firing());
  const spec = runsSpec(s, { steps: 3, seconds: 1 });
  assert.equal(s.sweepState("firing", spec), null);
  const first = s.sweep("firing", { ...spec, seconds: LONG });
  assert.equal(s.sweepState("firing", spec)?.running, true);
  const second = s.sweep("firing", spec);
  assert.deepEqual(await first, { points: [], cancelled: true });
  const r = await second;
  assert.equal(r.points.length, 3);
  const state = s.sweepState("firing", spec);
  assert.equal(state?.running, false);
  assert.equal(state?.progress, 1);
  assert.deepEqual(state?.result, r);
  // another part's component with the same label is another key
  assert.equal(s.sweepState("other", spec), null);
  assert.equal(s.sweepState("firing", { ...spec, y: "tiles.other.body[0].y" }), null);
  s.cancelSweep("firing", spec); // nothing running: nothing to cancel
});

test("stop() aborts every running sweep: afterward none notifies and onFrame never fires again (review g21AQF)", async () => {
  const { s, seen } = mount(await firing());
  const spec = runsSpec(s, { steps: 3, seconds: LONG });
  const done = s.sweep("firing", spec);
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(s.sweepState("firing", spec)?.running, true);
  s.stop();
  const before = seen.length;
  assert.deepEqual(await done, { points: [], cancelled: true });
  await new Promise((r) => setTimeout(r, 100));
  assert.equal(seen.length, before, "no frame after stop");
  assert.equal(s.sweepState("firing", spec)?.running, false, "the aborted sweep is marked done, silently");
});

test("a stopped session is final: a sweep after stop() runs nothing, and start() throws (verify-34)", async () => {
  const { s, seen } = mount(await firing());
  const spec = runsSpec(s, { steps: 3, seconds: 20 });
  s.stop();
  const before = seen.length;
  assert.deepEqual(await s.sweep("firing", spec), { points: [], cancelled: true });
  assert.equal(s.sweepState("firing", spec), null, "no sweep was started");
  assert.equal(seen.length, before);
  assert.throws(() => s.start(), /stopped/);
});

test("a snapshot or panel that throws every frame is one reported problem, and the frames go on (review LOW)", async () => {
  const w = await preset("site", "examples/scatter.js");
  const f = frames();
  const problems = [];
  let calls = 0;
  const s = createSession(w, { context: fakeContext(), requestFrame: f.requestFrame, decode: async () => ({}), onFrame: () => { calls++; throw new Error("the panel broke"); }, onProblem: (m) => problems.push(m) });
  await s.page.ready;
  s.start();
  for (let ms = 0; ms <= 500; ms += 16) f.tick(ms);
  assert.ok(calls > 10, "the frames went on");
  assert.deepEqual(problems, ["the panels threw: the panel broke"]);
});

test("a session on a workbench that did not build refuses", async () => {
  const w = await loadWorkbench({ packages: {}, glue: { path: "g.js", text: "export default () => 1;" } }, env);
  assert.throws(() => mount(w), /did not build/);
});

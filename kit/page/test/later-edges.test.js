// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// The edges of "a person who scrubs back is only looking" (Ben, 2026-11-30): what is not a new input or edit discards
// nothing (a Grip held and let go where it was, a blur's releases), and an edit made while the run stands on an
// instant discards the later history without playing any of it. On the lens bench, the synth and a counter: none of
// them a founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createPage } from "../index.js";
import { replay } from "../../run/index.js";
import { toNumber } from "../../define/rational.js";
import { lensPage, synthPage } from "../fixtures/controls-bench.js";
import { frames } from "../fixtures/bench.js";
import { tiny, composedFrom } from "../../run/test/helpers.js";
import { workbench } from "../../workbench/index.js";

const radius = { part: "b", grip: "radius", index: 0 };
const rebuilds = (pg) => pg.run.log.inputs.filter((e) => e.kind === "rebuild").length;

/** A lens page that has played a drag, scrubbed back to before it. */
function lookingBack(o) {
  const t = lensPage(o);
  const { page: pg, f } = t;
  pg.unlock();
  pg.start();
  let ms = 0;
  const play = (n = 10) => { for (let i = 0; i < n; i++) f.tick(ms += 16); };
  play(20);
  const ref = o?.ref ?? radius;
  const d = pg.grab(ref, [50, 50]);
  d.move([60, 50]);
  play(1);
  d.release();
  play(10);
  pg.driver.pause();
  const head = toNumber(pg.run.T);
  pg.run.rewind(0.1, { keepLater: true });
  pg.dropDrags();
  return { ...t, play, head };
}

test("a Grip held and let go where it was logs nothing, commits nothing and keeps the later history", () => {
  const { page: pg, play } = lookingBack();
  const had = rebuilds(pg);
  const d = pg.grab(radius, [50, 50]);
  d.move([50, 50]);
  d.flush?.();
  play(1);
  d.move([50, 50]);
  assert.equal(d.release(), null);
  assert.equal(rebuilds(pg), had);
  assert.ok(pg.run.later);
});

test("a Grip moved while looking back discards the history, and one moved and put back still commits", () => {
  const { page: pg, play } = lookingBack();
  const d = pg.grab(radius, [50, 50]);
  d.move([55, 50]);
  play(1);
  assert.equal(pg.run.later, null);
  d.move([50, 50]);
  assert.deepEqual(d.release(), { to: "arg.b.surface#0:0.radius", value: 10 });
});

test("a click on a Grip whose step moves the value off where it stood is an input", () => {
  const grips = { focus: { kind: "length", at: () => [10, 10], axis: () => [1, 0], to: () => "param.focus", step: 4 } };
  const ref = { part: "b", grip: "focus", index: 0 };
  const t = lensPage({ grips });
  const pg = t.page;
  pg.unlock();
  pg.run.runUntil(0.5);
  pg.run.rewind(0.1, { keepLater: true });
  const d = pg.grab(ref, [10, 10]);
  d.move([10, 10]);
  assert.deepEqual(d.release(), { to: "param.focus", value: 4 }, "5 snapped to the step of 4");
  assert.equal(pg.run.params("b").focus, 4);
  assert.equal(pg.run.later, null);
});

/** A part that keeps its param, on a clock or none; init throws for a record of size 13. */
function counter(clock) {
  const P = tiny("p", { state: { got: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => (clock === "none" ? { demand: true } : { tick: 1 }), init: (r) => { if (r.size === 13) throw new Error("no"); return { got: 0 }; }, step: (s, c) => ({ got: c.params.v }) });
  let w = workbench("c").part(P.grammar("p").param("v", { value: 1 }));
  if (clock === "none") w = w.clock("none");
  const composed = composedFrom(w.show("state"));
  const f = frames();
  const pg = createPage({ composed, runtimes: [P.runtime], requestFrame: f.requestFrame });
  const run = pg.run;
  pg.driver.pause();
  run.runUntil(0);
  pg.setParam("p", "v", 5);
  pg.setParam("p", "v", 7);
  const head = toNumber(run.T);
  run.rewind(0, { keepLater: true });
  const record = () => run.composed.parts[0].record;
  const replays = () => {
    const r = replay(composed, { runtimes: [P.runtime] }, JSON.parse(JSON.stringify(run.record())));
    assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  };
  return { page: pg, run, head, record, replays };
}
const params = (run) => run.log.inputs.filter((e) => e.kind === "param").map((e) => e.value);

for (const clock of ["none", "tick"]) {
  test(`an edit made on the instant a scrub stands on discards the history and plays none of it (clock ${clock})`, () => {
    const { page: pg, run, record, replays } = counter(clock);
    assert.ok(run.later);
    pg.logRebuild("p", { ...record(), size: 3 });
    assert.equal(run.later, null);
    assert.deepEqual(params(run), []);
    assert.equal(run.params("p").v, 1);
    assert.equal(run.composed.parts[0].record.size, 3);
    run.runUntil(5);
    assert.equal(run.params("p").v, 1, "nothing of the history ever plays again");
    replays();
  });

  test(`a failed or refused edit made there keeps all of the history (clock ${clock})`, () => {
    const { page: pg, run, head, record, replays } = counter(clock);
    assert.throws(() => pg.logRebuild("nope", record()), /N009|names no part/);
    assert.deepEqual(params(run), [], "a refused edit plays nothing");
    assert.equal(toNumber(run.later), head);
    pg.logRebuild("p", { ...record(), size: 13 });
    assert.notEqual(run.composed.parts[0].record.size, 13, "it did not take");
    run.runUntil(head);
    assert.deepEqual(params(run), [5, 7]);
    assert.equal(run.params("p").v, 7);
    replays();
  });

  test(`a param edit made there discards the history and plays none of it (clock ${clock})`, () => {
    const { page: pg, run, replays } = counter(clock);
    assert.deepEqual(pg.setParam("p", "v", 9), []);
    assert.equal(run.later, null);
    assert.deepEqual(params(run), [9]);
    replays();
  });
}

/** The synth's records of one Control in the log, in order. */
const records = (pg, name) => pg.run.log.inputs.filter((e) => e.kind === "control" && e.name === name).map((e) => e.value);

/** A synth page with a key held since `T` 0.5 and the run at 1. */
function held(code) {
  const { page: pg, kit } = synthPage();
  pg.unlock();
  pg.driver.pause();
  pg.run.runUntil(0.5);
  pg.key({ type: "keydown", code });
  pg.run.runUntil(1);
  const replays = () => {
    const r = replay(kit.composed, { runtimes: kit.runtimes, packages: kit.packages }, JSON.parse(JSON.stringify(pg.run.record())));
    assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  };
  return { page: pg, replays };
}

for (const [code, name, off] of [["KeyH", "pads", (v) => v.hold === false], ["KeyS", "notes", (v) => v.on === false]]) {
  for (const [where, to] of [["before", 0.25], ["after", 0.75]]) {
    test(`a blur while looking back ${where} the press keeps the history, and ${name} is not left held when it has played`, () => {
      const { page: pg, replays } = held(code);
      pg.run.rewind(to, { keepLater: true });
      pg.blur();
      assert.ok(pg.run.later);
      pg.run.runUntil(pg.run.later);
      pg.run.runUntil(2);
      assert.ok(off(records(pg, name).at(-1)), JSON.stringify(records(pg, name)));
      replays();
    });
  }

  test(`a new input after that blur discards the release put at the history's end with it (${name})`, () => {
    const { page: pg, replays } = held(code);
    pg.run.rewind(0.25, { keepLater: true });
    pg.blur();
    pg.key({ type: "keydown", code: "KeyM" });
    assert.equal(pg.run.later, null);
    pg.run.runUntil(2);
    assert.equal(records(pg, name).length, 1, "only the release made where the run stood");
    replays();
  });
}

test("a person's own keyup while looking back is a new input", () => {
  const { page: pg } = held("KeyH");
  pg.run.rewind(0.75, { keepLater: true });
  pg.key({ type: "keyup", code: "KeyH" });
  assert.equal(pg.run.later, null);
});

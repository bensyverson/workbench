// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// An edit in a run made from a log, before its first move, where a param wire's input stamped at the at-once stamp
// waits behind the instant that made it: the run judges it after that instant, so the question and the call refuse a
// value it would not apply, and page.setParam tells its caller.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createPage } from "../index.js";
import { frames } from "../fixtures/bench.js";
import { greenhouse } from "../../run/test/param-judge-walk.js";

const fromLog = () => {
  const g = greenhouse("tick");
  return createPage({ composed: g.composed, runtimes: g.options.runtimes, requestFrame: frames().requestFrame, run: { build: g.options.build, inputs: [{ kind: "param", T: 0, part: "vent", name: "level", value: 1, wire: "sensor.out.v" }] } });
};

test("setParam answers with the run's refusal of an edit in a run made from a log, which stays unmoved", () => {
  const pg = fromLog();
  assert.deepEqual(pg.setParam("vent", "bore", 7).map((d) => [d.code, d.part]), [["N017", "vent"]]);
  assert.deepEqual([pg.run.params("vent").bore, pg.run.log.inputs.length, pg.run.hashes.length], [1, 1, 0]);
  assert.deepEqual(pg.setParam("vent", "bore", 2), [], "a value the part builds with is taken");
  assert.equal(pg.run.params("vent").bore, 2);
});

// Review finding (rev-judge, 2026-11-29): a wired Control's commit asks only run.refusal, with no note to read, so in
// the state above it handed the host a value the run would then not apply (C5). The page's own build call, gone with
// 372f741, refused a value that never builds (a bore of 7).
test("rev-judge F4: in a run made from a log, before its first move, run.refusal does not answer \"taken\" for a value that never builds", () => {
  assert.notEqual(fromLog().run.refusal({ kind: "param", part: "vent", name: "bore", value: 7 }), null);
});

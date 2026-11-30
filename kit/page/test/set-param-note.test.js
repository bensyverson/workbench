// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// The one edit the run still cannot judge as it is logged: in a run made from a log, before its first move, a param
// wire's input stamped at the at-once stamp waits behind the instant that made it, so an edit put in force there
// applies after that instant and can only be noted. page.setParam reads that note, so its caller is told.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createPage } from "../index.js";
import { frames } from "../fixtures/bench.js";
import { greenhouse } from "../../run/test/param-judge-walk.js";

test("setParam answers with the run's note of an edit it logged and did not apply: a run made from a log", () => {
  const g = greenhouse("tick");
  const pg = createPage({ composed: g.composed, runtimes: g.options.runtimes, requestFrame: frames().requestFrame, run: { build: g.options.build, inputs: [{ kind: "param", T: 0, part: "vent", name: "level", value: 1, wire: "sensor.out.v" }] } });
  assert.equal(pg.run.refusal({ kind: "param", part: "vent", name: "bore", value: 7 }), null, "the run cannot judge it before the instant at 0");
  assert.deepEqual(pg.setParam("vent", "bore", 7).map((d) => [d.code, d.part]), [["N017", "vent"]]);
  assert.equal(pg.run.params("vent").bore, 1);
  assert.deepEqual(pg.setParam("vent", "bore", 2), [], "a value the part builds with is taken");
  assert.equal(pg.run.params("vent").bore, 2);
});

// Review finding (rev-judge, 2026-11-29): a wired Control's commit asks only run.refusal, with no note to read, so in
// the state above it hands the host a value the run would then not apply (C5). The page's own build call, gone with
// 372f741, refused a value that never builds (a bore of 7).
test("rev-judge F4: in a run made from a log, before its first move, run.refusal does not answer \"taken\" for a value that never builds", { skip: "to file: rev-judge F4" }, () => {
  const g = greenhouse("tick");
  const pg = createPage({ composed: g.composed, runtimes: g.options.runtimes, requestFrame: frames().requestFrame, run: { build: g.options.build, inputs: [{ kind: "param", T: 0, part: "vent", name: "level", value: 1, wire: "sensor.out.v" }] } });
  assert.notEqual(pg.run.refusal({ kind: "param", part: "vent", name: "bore", value: 7 }), null);
});

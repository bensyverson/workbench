// i3JLFj: the why text is a function of the run's builds, so the panels build it once per build event, not once a draw.
import { test } from "node:test";
import assert from "node:assert/strict";
import { whyCache } from "../why-cache.js";

/** A run with a builds list and a why that counts its calls. */
function fakeRun() {
  const run = { builds: /** @type {object[]} */ ([]), calls: 0, why: () => { run.calls += 1; return `why ${run.builds.length}`; } };
  return run;
}

test("i3JLFj. the why text is built once while the builds stand, and again when one is added", () => {
  const run = fakeRun();
  const why = whyCache(run);
  assert.equal(why(), "why 0");
  for (let i = 0; i < 100; i++) why();
  assert.equal(run.calls, 1, "a hundred draws, one build");
  run.builds.push({});
  assert.equal(why(), "why 1");
  assert.equal(run.calls, 2);
});

test("i3JLFj. a rewind that takes a build off and a new build in its place is a change, though the count is the same", () => {
  const run = fakeRun();
  run.builds.push({}, {});
  const why = whyCache(run);
  why();
  run.builds.pop();
  assert.equal(why(), "why 1");
  run.builds.push({});
  assert.equal(why(), "why 2");
  assert.equal(run.calls, 3);
  run.builds.pop();
  run.builds.push({}); // another build at the same count
  why();
  assert.equal(run.calls, 4);
});

test("i3JLFj. a call with a part or a time is not cached, and a throw is not remembered", () => {
  const run = fakeRun();
  const why = whyCache(run);
  why("a"); why("a");
  assert.equal(run.calls, 2);
  run.why = () => { throw new Error("no part"); };
  assert.throws(() => whyCache(run)(), /no part/);
});

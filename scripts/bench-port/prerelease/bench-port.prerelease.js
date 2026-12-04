// Both references on every input, the whole picture included (the interpreter takes about ten seconds for one).
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkLeg } from "../checker/leg.js";

const fixture = (/** @type {string} */ name) => new URL(`../fixtures/${name}/`, import.meta.url).pathname;

test("the scene reference passes every entry, and the whole picture fits the budgets", async () => {
  const r = await checkLeg("scene", fixture("scene-ref"));
  assert.deepEqual(r.entries.map((e) => [e.name, e.declared.status, e.declared.tier]), [["camera", "pass", "bench"], ["blurAt", "pass", "bench"], ["limits", "pass", "bench"], ["project", "pass", "bench"], ["depthAt", "pass", "cpu"], ["pixelLevels", "pass", "cpu"], ["photograph", "pass", "cpu"]]);
  assert.deepEqual(r.together, []);
});

test("the lens reference passes the entries it writes on every input", async () => {
  const r = await checkLeg("lens", fixture("lens-ref"), { only: ["indices", "sag", "firstOrder", "traceRay", "atPlane"] });
  assert.deepEqual(r.entries.map((e) => e.declared.status), ["pass", "pass", "pass", "pass", "pass"]);
});

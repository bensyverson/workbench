// The references on every input, scene's whole picture included (the interpreter takes about ten seconds for one).
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkLeg } from "../checker/leg.js";

const fixture = (/** @type {string} */ name) => new URL(`../fixtures/${name}/`, import.meta.url).pathname;

test("the scene reference passes every entry, and the whole picture fits the budgets", async () => {
  const r = await checkLeg("scene", fixture("scene-ref"));
  assert.deepEqual(r.entries.map((e) => [e.name, e.declared.status, e.declared.tier]), [["camera", "pass", "bench"], ["blurAt", "pass", "bench"], ["limits", "pass", "bench"], ["project", "pass", "bench"], ["depthAt", "pass", "cpu"], ["pixelLevels", "pass", "cpu"], ["photograph", "pass", "cpu"]]);
  assert.deepEqual(r.together, []);
});

test("the grotesk reference meets every entry on every input, declared or proposed", async () => {
  const r = await checkLeg("grotesk", fixture("grotesk-ref"));
  assert.deepEqual(r.problems, []);
  const how = (/** @type {(typeof r.entries)[number]} */ e) => (e.declared.status === "pass" ? "declared" : e.proposed?.status === "pass" ? "proposed" : `${e.declared.status}, ${e.proposed?.status}`);
  assert.deepEqual(Object.fromEntries(r.entries.map((e) => [e.name, how(e)])), {
    path: "proposed", poly: "declared", ring: "proposed", band: "declared", shift: "proposed", shear: "proposed",
    rot180: "proposed", bounds: "declared", pathData: "declared", fromPathData: "proposed", faceOf: "declared",
    LOWER: "proposed", MARKS: "proposed", notdef: "proposed", customGlyph: "proposed", nameOf: "declared", buildFace: "declared",
  });
  // one library cannot hold both: bounds and pathData take a bounded list as entries and a growable one from buildFace
  assert.deepEqual([...new Set(r.together?.map((d) => d.code))], ["L014"]);
});

test("the lens reference passes the entries it writes on every input, but the trace the verifier refuses", async () => {
  const r = await checkLeg("lens", fixture("lens-ref"), { only: ["indices", "sag", "firstOrder", "traceRay", "atPlane"] });
  assert.deepEqual(r.entries.map((e) => e.declared.status), ["pass", "pass", "pass", "invalid", "pass"]);
});

test("the synth reference passes every entry on every input, two of them only under a proposal", async () => {
  const r = await checkLeg("synth", fixture("synth-ref"));
  const status = (/** @type {(typeof r.entries)[number]} */ e) => [e.name, e.declared.status, e.proposed?.status ?? null];
  const proposed = ["release", "stepEnv", "patchOfRecord", "exportWav"];
  assert.deepEqual(r.entries.map(status), r.entries.map((e) => (proposed.includes(e.name) ? [e.name, "open", "pass"] : e.name === "order" || e.name === "orderedOps" ? [e.name, "refused", "pass"] : [e.name, "pass", null])));
  assert.equal(r.entries.length, 19);
  assert.deepEqual(r.together, []);
});

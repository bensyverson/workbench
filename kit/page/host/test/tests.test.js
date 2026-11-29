// The host's Tests row (leaf ceE4ib): a package's manifest tests run from what the host loaded (`runLoadedTests`), and a
// failed test opens as a preset (`wirePage: false`, the test's log as the run's inputs) paused at the failing instant.
// A package with no tests has no row. The package is the survey's rover (examples/survey/rover, no founding example),
// given tests here: a manifest's `tests` are not among its hashed files, so they are written into the manifest held.
import { test } from "node:test";
import assert from "node:assert/strict";
import { fakeContext, frames } from "../../fixtures/bench.js";
import { loadPackagesOnly, loadPreset, runLoadedTests, packagesWithTests } from "../load.js";
import { createSession } from "../session.js";
import { env, surveyPackages } from "./examples-fixture.js";

const EAST = { up: false, down: false, left: false, right: true };
// the rover starts at x = 20 and drives 30 m a second, a meter a step: the record sent at 0.5 s reaches the step at
// 0.5 s, and the sixteen steps from there to 1 s take it to 36
const DRIVE = { name: "drive-goes-east", example: "examples/scout.js", inputs: [{ T: 0.5, in: "drive", value: EAST }], expect: [{ at: 0.25, state: { x: 20 } }, { at: 1, state: { x: 36 } }] };

/** The rover package's files with these tests (none: the package as it is). @param {any[] | null} tests @returns {Record<string, string | Uint8Array>} */
function files(tests) {
  const rover = surveyPackages(["rover"]).rover;
  return tests ? { ...rover, "wb-package.json": JSON.stringify({ ...JSON.parse(String(rover["wb-package.json"])), tests }, null, 2) } : rover;
}

test("a package with no tests has no Tests row, and running them is clean", async () => {
  const loaded = await loadPackagesOnly({ rover: files(null) }, env);
  assert.deepEqual(packagesWithTests(loaded), []);
  assert.deepEqual(await runLoadedTests(loaded, env), []);
});

test("a package with tests is listed, and its tests run from what the host loaded: pass and fail, by package", async () => {
  const bad = { ...DRIVE, name: "wrong", expect: [{ at: 1, state: { x: 99 } }] };
  const loaded = await loadPackagesOnly({ rover: files([DRIVE, bad]) }, env);
  assert.deepEqual(loaded.diagnostics, []);
  assert.deepEqual(packagesWithTests(loaded).map((p) => [p.name, p.tests.map((t) => t.name)]), [["rover", ["drive-goes-east", "wrong"]]]);
  const r = await runLoadedTests(loaded, env);
  assert.deepEqual(r.map((x) => x.package), ["rover"]);
  assert.deepEqual(r[0].results.map((x) => [x.name, x.ok]), [["drive-goes-east", true], ["wrong", false]]);
  assert.deepEqual(r[0].diagnostics.map((d) => d.code), ["H006"]);
});

test("a failed test opens as a preset with its log, paused at the failing instant, the state the test read", async () => {
  const bad = { ...DRIVE, name: "wrong", expect: [{ at: 1, state: { x: 99 } }] };
  const packages = { rover: files([bad]) };
  const loaded = await loadPackagesOnly(packages, env);
  const [r] = await runLoadedTests(loaded, env);
  const failed = r.diagnostics[0];
  assert.equal(failed.at, 1);
  const result = r.results[0];
  const w = await loadPreset({ packages, package: "rover", example: "examples/scout.js", wirePage: false }, env);
  assert.deepEqual(w.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames();
  const s = createSession(w, { context: fakeContext(), requestFrame: f.requestFrame, run: { inputs: result.log.inputs, seed: result.log.header.seed } });
  s.seek(failed.at);
  assert.equal(s.page.driver.paused, true);
  assert.equal(s.page.run.seconds, 1);
  assert.equal(s.page.run.state(s.snapshot().parts[0].part).x, 36);
  assert.ok(s.page.run.log.inputs.some((/** @type {any} */ i) => i.kind === "in" && i.name === "drive"));
});

test("a preset loaded with the page wired (the default) refuses a test's in input, which is why Open does not wire it", async () => {
  const packages = { rover: files(null) };
  const w = await loadPreset({ packages, package: "rover", example: "examples/scout.js" }, env);
  const s = createSession(w, { context: fakeContext(), requestFrame: frames().requestFrame });
  assert.throws(() => s.page.run.input({ kind: "in", T: 1, part: s.snapshot().parts[0].part, name: "drive", value: EAST }), /N011/);
});

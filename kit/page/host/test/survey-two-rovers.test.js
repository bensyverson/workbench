// @ts-nocheck: loaded workbenches are generated, which TypeScript cannot follow here.
// examples/survey/two-rovers.workbench.js: two rovers, one probe each on one ground, one tally. The ground declares its
// probes by name (a port family), and a sample within reach of any probe is taken once.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { loadWorkbench } from "../../../core/load.js";
import { createSession } from "../session.js";
import { env, ROOT, SURVEY, surveyPackages, errors } from "./examples-fixture.js";

const glueText = () => readFileSync(`${ROOT}${SURVEY.dir}/two-rovers.workbench.js`, "utf8");

/** The two-rovers workbench as the page loads it, paused after its first step, with `glue` as its text. @param {string} [glue] */
async function session(glue = glueText()) {
  const loaded = await loadWorkbench({ packages: surveyPackages(), glue: { path: "two-rovers.workbench.js", text: glue } }, env);
  assert.deepEqual(errors(loaded), []);
  const s = createSession(loaded, { frame: () => {} });
  s.page.unlock();
  s.pause();
  s.step();
  s.step();
  return s;
}
const left = (s) => s.viewSnapshot("ground", "ground").state.left;
const found = (s) => s.viewSnapshot("log", "plate").state.found;

test("the second rover's probe takes the sample it stands on, once, and the tally counts it", async () => {
  const s = await session();
  // ranger starts on the sample at (100, 80); scout starts 80 m away from every sample
  assert.equal(left(s), 4);
  assert.equal(found(s), 1);
  for (let i = 0; i < 10; i++) s.step();
  assert.equal(found(s), 1);
});

test("without the wire from the second rover to its probe, that sample stays", async () => {
  const s = await session(glueText().replace("    .wire(ranger.out.at, ground.in.probe.ranger)\n", ""));
  assert.equal(left(s), 5);
  assert.equal(found(s), 0);
});

test("driving takes a sample for the first rover too; one tally counts both", async () => {
  const s = await session();
  assert.equal(s.key({ type: "keydown", code: "ArrowRight" }), true);
  // scout drives east from (20, 50) to the sample at (40, 50): 20 m at 30 m/s is under a second
  for (let i = 0; i < 40; i++) s.step();
  assert.equal(s.key({ type: "keyup", code: "ArrowRight" }), true);
  assert.equal(found(s), 2);
  assert.equal(left(s), 3);
});

// @ts-nocheck: loaded workbenches are generated, which TypeScript cannot follow here.
// What kit/API.md says of a Control that no `controls` view shows and of a button that sends one record each press,
// on examples/survey's rover (no game's pad), whose layout here places no `controls` view.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../../../core/load.js";
import { createSession } from "../session.js";
import { renderDiagnostics } from "../view-check.js";
import { plant } from "../fixtures/render-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../examples/survey/${p}`, import.meta.url));

/** The survey with no `controls` view placed, and its rover counting in `driven` the records each step is handed. */
async function survey() {
  const rover = await plant(readPackageDir(dir("rover")), "rover.runtime.js", (t) =>
    t.replace("step(state, { dt, inputs, params }) {", "step(state, { dt, inputs, params }) {\n    return { ...state, driven: state.driven + inputs.drive.length };"));
  const glue = readFileSync(dir("workbench.js"), "utf8").replace('cell: "controls"', 'cell: "diagnostics"');
  assert.doesNotMatch(glue, /"controls"/);
  const loaded = await loadWorkbench({ packages: { rover, site: readPackageDir(dir("site")), tally: readPackageDir(dir("tally")), diagnostics: readPackageDir(dir("diagnostics")) }, glue: { path: "workbench.js", text: glue } }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const session = createSession(loaded, { frame: () => {} });
  session.page.unlock();
  session.pause();
  return session;
}
const taken = (session) => session.viewSnapshot("scout", "rover").state.driven;
// a record is taken at the first instant after the one it was logged at
const advance = (session) => { session.step(); session.step(); };
const record = { up: true, down: false, left: false, right: false };

test("a wired Control's keys play, and it keeps its on-screen form, with no controls view in the layout", async () => {
  const session = await survey();
  assert.deepEqual(session.forms().map((f) => f.name), ["scout.drive"]);
  assert.equal(session.key({ type: "keydown", code: "ArrowRight" }), true);
  advance(session);
  assert.equal(taken(session), 1);
});

test("each press of a button that sends one record is delivered, equal to the last or not", async () => {
  const session = await survey();
  const press = () => assert.deepEqual(session.viewEvent("scout", "wb-control", { control: "drive", value: record }, "rover"), []);
  press();
  advance(session);
  assert.equal(taken(session), 1);
  press();
  advance(session);
  assert.equal(taken(session), 2);
  // two presses before one step are two records
  press();
  press();
  advance(session);
  assert.equal(taken(session), 4);
});

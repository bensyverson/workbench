// @ts-nocheck: reaches into the examples' loaded records.
// The load's check of a tool's previews (view-check.js, kit/view's checkTool): a tool has no run, so its previews are
// all that can be checked, and a workbench that builds checks them whether or not it can run. The tool is a count of
// problems, placed on the survey, which is no game.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../../../core/core.js";
import { createSession } from "../session.js";
import { headless } from "../view-check.js";
import { hashText } from "../../../package/index.js";
import { KIT_VERSION } from "../../../define/index.js";
import { env, surveyPackages, surveyGlue, SURVEY } from "./examples-fixture.js";

const TOOL = 'import { defineTool } from "kit/define";\nexport const tally9 = defineTool("count", { reads: ["diagnostics"], views: { total: { panel: "./total.js" } } });\n';
const CLEAN = 'export function layout({ diagnostics }, ui) { return ui.col({}, ui.text(String(diagnostics.length))); }\nexport const previews = { none: { snapshot: { diagnostics: [] } } };\n';

async function countPackage(panel) {
  const sources = { "count.tool.js": TOOL, "total.js": panel };
  const files = Object.fromEntries(await Promise.all(Object.entries(sources).map(async ([path, text]) => [path, await hashText(text)])));
  const manifest = { name: "count", version: "0.1.0", kit: KIT_VERSION, entry: { tool: "count.tool.js" }, modules: ["total.js"], files };
  return { ...sources, "wb-package.json": JSON.stringify(manifest) };
}

const PLACED = surveyGlue()
  .replace('import { tally } from "tally";', 'import { tally } from "tally";\nimport { tally9 } from "count";')
  .replace('cell: "controls"', "cell: tally9.view.total");

/** The survey with the count tool placed, opened in a Core as the page opens it. */
async function opened(panel, o = {}) {
  const h = headless();
  const core = createCore({ env, requestFrame: h.requestFrame, createSession });
  const packages = surveyPackages();
  if (o.noRuntime) {
    const manifest = JSON.parse(packages.tally["wb-package.json"]);
    delete manifest.entry.runtime;
    delete manifest.files["tally.runtime.js"];
    delete packages.tally["tally.runtime.js"];
    packages.tally["wb-package.json"] = JSON.stringify(manifest);
  }
  core.add({ packages: { ...packages, count: await countPackage(panel) }, glue: { path: SURVEY.glue, text: o.glue ?? PLACED } });
  await core.open();
  return core;
}
const checked = (core) => core.diagnostics().filter((d) => /^[WG]\d/.test(d.code));

test("a tool whose previews are sound adds nothing", async () => {
  const core = await opened(CLEAN);
  assert.equal(core.status, "running", JSON.stringify(core.diagnostics()));
  assert.deepEqual(checked(core), []);
});

test("a preview the layout throws on is listed under the tool's package, in its panel file", async () => {
  const core = await opened(CLEAN.replace("String(diagnostics.length)", "diagnostics[0].message"));
  const [d, ...more] = checked(core);
  assert.deepEqual(more, []);
  assert.equal(d.code, "W001");
  assert.equal(d.source, "package count");
  assert.equal(d.file, "total.js");
  assert.match(d.message, /count\.view\.total.*preview none/s);
});

test("a tool view with no preview is W011, and a panel file that does not load is W008", async () => {
  const none = await opened("export function layout(s, ui) { return ui.col({}); }\n");
  assert.deepEqual(checked(none).map((d) => d.code), ["W011"]);
  const broken = await opened(`throw new Error("no");\n${CLEAN}`);
  assert.deepEqual(checked(broken).map((d) => d.code), ["W008"]);
});

test("a workbench that builds and cannot run still has its tool's previews checked", async () => {
  const core = await opened(CLEAN.replace("snapshot: { diagnostics: [] }", "snapshot: {}"), { noRuntime: true });
  assert.equal(core.status, "unrunnable", JSON.stringify(core.diagnostics()));
  assert.deepEqual(checked(core).map((d) => d.code), ["W011"]);
});

test("a text built again checks them again, and lists them once", async () => {
  const core = await opened(CLEAN.replace("snapshot: { diagnostics: [] }", "snapshot: {}"));
  assert.equal((await core.apply(PLACED.replace('"reach", { value: 6', '"reach", { value: 7'))).ok, true);
  assert.deepEqual(checked(core).map((d) => d.code), ["W011"]);
});

test("a text that does not build says only why it does not", async () => {
  const core = await opened(CLEAN.replace("snapshot: { diagnostics: [] }", "snapshot: {}"));
  const r = await core.apply(PLACED.replace(".part(log)", ".part(nope)"));
  assert.equal(r.ok, false);
  assert.deepEqual(r.diagnostics.filter((d) => /^[WG]\d/.test(d.code)), []);
});

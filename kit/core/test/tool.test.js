// @ts-nocheck: reaches into the examples' loaded records.
// What the Core gives a tool: the facts it reads, and the one action, reveal, which sets the selection. Nothing of it
// is logged. The workbench is the survey, which is no game.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../core.js";
import { createSession } from "../../page/host/session.js";
import { headless } from "../../page/host/view-check.js";
import { hashText } from "../../package/index.js";
import { KIT_VERSION } from "../../define/index.js";
import { env, surveyPackages, surveyGlue, SURVEY } from "../../page/host/test/examples-fixture.js";

const GOOD = surveyGlue();
const TOOL = { name: "notes", view: "list", acts: ["reveal"] };

async function opened(text = GOOD) {
  const h = headless();
  const core = createCore({ env, requestFrame: h.requestFrame, createSession });
  const notices = [];
  core.subscribe((change) => notices.push(change));
  core.add({ packages: surveyPackages(), glue: { path: SURVEY.glue, text } });
  await core.open();
  return { core, h, notices };
}
const mine = (core) => core.diagnostics().filter((d) => d.source === "tool");

test("facts gives only what is asked for, as plain frozen copies of the one list", async () => {
  const { core } = await opened();
  assert.deepEqual(core.facts([]), {});
  core.problem("something went wrong");
  const facts = core.facts(["diagnostics"]);
  assert.deepEqual(Object.keys(facts), ["diagnostics"]);
  assert.deepEqual(facts.diagnostics, core.diagnostics());
  assert.ok(Object.isFrozen(facts) && Object.isFrozen(facts.diagnostics) && facts.diagnostics.every(Object.isFrozen));
  assert.notEqual(facts.diagnostics[0], core.diagnostics()[0], "a tool cannot change what the Core holds");
});

test("reveal of a line of the workbench file sets the selection and says so, every time", async () => {
  const { core, notices } = await opened();
  assert.equal(core.selection, null);
  notices.length = 0;
  assert.equal(core.act(TOOL, "reveal", { file: SURVEY.glue, line: 3 }), true);
  assert.deepEqual(core.selection, { file: SURVEY.glue, line: 3 });
  assert.deepEqual(notices, ["selection"]);
  assert.equal(core.act(TOOL, "reveal", { file: SURVEY.glue, line: 3 }), true);
  assert.deepEqual(notices, ["selection", "selection"], "pressed again, the editor is told again");
  assert.deepEqual(mine(core), []);
});

test("reveal is not logged: the run's record of inputs is as it was", async () => {
  const { core, h } = await opened();
  core.run.page.unlock();
  h.frames(3);
  const before = JSON.stringify(core.run.page.run.record().inputs);
  core.act(TOOL, "reveal", { file: SURVEY.glue, line: 1 });
  assert.equal(JSON.stringify(core.run.page.run.record().inputs), before);
});

test("H019: another file, or a line past the text, is a diagnostic that says so, listed once", async () => {
  const { core, notices } = await opened();
  assert.equal(core.act(TOOL, "reveal", { file: "tally/tally.runtime.js", line: 2 }), false);
  assert.equal(core.selection, null);
  let [d] = mine(core);
  assert.equal(d.code, "H019");
  assert.match(d.message, /workbench\.js.*not tally\/tally\.runtime\.js/s);
  assert.ok(d.fix);
  assert.ok(notices.includes("diagnostics"));
  core.act(TOOL, "reveal", { file: "tally/tally.runtime.js", line: 2 });
  assert.equal(mine(core).length, 1, "the same refusal is not listed twice");

  assert.equal(core.act(TOOL, "reveal", { file: SURVEY.glue, line: GOOD.split("\n").length + 5 }), false);
  [, d] = mine(core);
  assert.equal(d.code, "H019");
  assert.match(d.message, /line \d+/);
});

test("H018: an action the tool does not declare, one there is none of, or a with of the wrong shape", async () => {
  const { core } = await opened();
  assert.equal(core.act({ ...TOOL, acts: [] }, "reveal", { file: SURVEY.glue, line: 1 }), false);
  assert.equal(core.act(TOOL, "pause", {}), false);
  assert.equal(core.act(TOOL, "reveal", { file: SURVEY.glue }), false);
  assert.deepEqual(mine(core).map((d) => d.code), ["H018", "H018", "H018"]);
  for (const d of mine(core)) { assert.match(d.message, /notes\.view\.list/); assert.ok(d.fix); }
  assert.equal(core.selection, null);
});

test("the selection is dropped when the text moves, since its line may be another's", async () => {
  const { core, notices } = await opened();
  core.act(TOOL, "reveal", { file: SURVEY.glue, line: 2 });
  notices.length = 0;
  assert.equal((await core.apply(GOOD.replace('"reach", { value: 6', '"reach", { value: 7'))).ok, true);
  assert.equal(core.selection, null);
  assert.ok(notices.includes("selection"));
});

test("a text that did not build can still be revealed in: the editor holds it", async () => {
  const broken = GOOD.replace(".part(log)", ".part(nope)");
  const { core } = await opened(broken);
  assert.equal(core.status, "unbuilt");
  assert.equal(core.act(TOOL, "reveal", { file: SURVEY.glue, line: 2 }), true);
});

test("listedOnce lists what the list does not already say", async () => {
  const { core } = await opened();
  const d = { code: "H015", severity: "error", message: "a view failed" };
  core.listedOnce("tool", [d]);
  core.listedOnce("tool", [d]);
  assert.equal(mine(core).length, 1);
});

test("a workbench file imports a tool by name and places its view", async () => {
  const sources = {
    "notes.tool.js": 'import { defineTool } from "kit/define";\nexport const notes = defineTool("notes", { reads: ["diagnostics"], views: { list: { panel: "./list.js" } } });\n',
    "list.js": "export function layout(s, ui) { return ui.col({}); }\nexport const previews = { clean: { snapshot: { diagnostics: [] } } };\n",
  };
  const files = Object.fromEntries(await Promise.all(Object.entries(sources).map(async ([path, text]) => [path, await hashText(text)])));
  const manifest = { name: "notes", version: "0.1.0", kit: KIT_VERSION, entry: { tool: "notes.tool.js" }, modules: ["list.js"], files };
  const text = GOOD.replace('import { tally } from "tally";', 'import { tally } from "tally";\nimport { notes } from "notes";').replace('cell: "controls"', "cell: notes.view.list");
  const h = headless();
  const core = createCore({ env, requestFrame: h.requestFrame, createSession });
  core.add({ packages: { ...surveyPackages(), notes: { ...sources, "wb-package.json": JSON.stringify(manifest) } }, glue: { path: SURVEY.glue, text } });
  await core.open();
  assert.equal(core.status, "running", JSON.stringify(core.diagnostics()));
  assert.deepEqual(core.diagnostics().filter((d) => d.severity === "error"), []);
  assert.deepEqual(core.loaded.composed.layout.items[1], { kind: "tool", tool: "notes", view: "list", label: "list", panel: "./list.js" });
});

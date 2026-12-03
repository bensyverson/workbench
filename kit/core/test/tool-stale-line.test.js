// @ts-nocheck: reaches into the examples' loaded records.
// After a text is put in force, the list describes that text: what the text's build, composition and render check found
// replaces what the earlier text's did (lines included, so a tool's reveal marks the right one), and what loading the
// packages found stands. The workbench is the survey, with and without its tool.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../core.js";
import { createSession } from "../../page/host/session.js";
import { headless } from "../../page/host/view-check.js";
import { env, surveyPackages, surveyGlue, SURVEY } from "../../page/host/test/examples-fixture.js";
import { hashText, MANIFEST_PATH } from "../../package/index.js";

// the survey with a wire that only repeats the automatic one, for a warning of the composition at a line (S130)
const REPEATED = surveyGlue()
  .replace("import { workbench }", "import { workbench, page }")
  .replace("    .part(log)\n", "    .part(log)\n    .wire(page.out.drive, scout.in.drive)\n");
const NO_TOOL = REPEATED.replace('import { diagnostics } from "diagnostics";\n', "").replace("      { share: 1, cell: diagnostics.view.problems },\n", "");
const COMMENTS = "// one\n// two\n// three\n";

async function opened(text, packages = surveyPackages()) {
  const core = createCore({ env, requestFrame: headless().requestFrame, createSession });
  core.add({ packages, glue: { path: SURVEY.glue, text } });
  await core.open();
  return core;
}
const coded = (core, code) => core.diagnostics().filter((d) => d.code === code);
/** The text of the one line the diagnostic of this code is placed on. */
const lineOf = (core, code) => {
  const found = coded(core, code);
  assert.equal(found.length, 1, `one ${code}: ${JSON.stringify(core.diagnostics())}`);
  return core.text.split("\n")[found[0].line - 1];
};
/** Applies a text the run in front takes as an edit. */
async function inPlace(core, apply) {
  const run = core.run;
  const r = await apply();
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(core.run, run, "put in force in place");
}

for (const [what, text, packages] of [["", REPEATED, SURVEY.packages], [" of a workbench that places no tool", NO_TOOL, ["site", "rover", "tally"]]]) {
  test(`after an in-place Apply, undo and redo${what}, a diagnostic's line is its line in the text in force`, async () => {
    const core = await opened(text, surveyPackages(packages));
    const was = lineOf(core, "S130");
    const line = coded(core, "S130")[0].line;
    await inPlace(core, () => core.apply(`${COMMENTS}${text}`));
    assert.equal(coded(core, "S130")[0].line, line + 3);
    assert.equal(lineOf(core, "S130"), was);
    await inPlace(core, () => core.undo());
    assert.equal(coded(core, "S130")[0].line, line);
    await inPlace(core, () => core.redo());
    assert.equal(coded(core, "S130")[0].line, line + 3);
    assert.equal(lineOf(core, "S130"), was);
  });
}

test("after a write-back, what is still true is listed once, at its line in the text written", async () => {
  const core = await opened(REPEATED);
  const was = lineOf(core, "S130");
  await inPlace(core, () => core.apply(`${COMMENTS}${REPEATED}`));
  await inPlace(core, () => core.write({ part: "ground", to: "param.reach", value: 7 }));
  assert.match(core.text, /"reach", \{ value: 7/);
  assert.equal(lineOf(core, "S130"), was);
});

/** The survey's packages, the rover's view reading a param `boost`, which lowers only for a Program that declares it. */
async function boosted() {
  const packages = surveyPackages();
  const files = { ...packages.rover };
  const from = "reads: { driving:", ui = String(files["rover.ui.js"]);
  assert.ok(ui.includes(from));
  files["rover.ui.js"] = ui.replace(from, "reads: { boost: (s, $) => $.boost, driving:");
  const manifest = JSON.parse(String(files[MANIFEST_PATH]));
  manifest.files["rover.ui.js"] = await hashText(files["rover.ui.js"]);
  files[MANIFEST_PATH] = `${JSON.stringify(manifest, null, 2)}\n`;
  return { ...packages, rover: files };
}

test("an in-place edit that fixes a diagnostic of the build drops it, and one that causes it again lists it", async () => {
  const glue = surveyGlue();
  const declared = glue.replace('.param("speed",', '.param("boost", { value: 1, min: 0, max: 2 })\n    .param("speed",');
  assert.notEqual(declared, glue);
  const core = await opened(glue, await boosted());
  const unread = () => core.diagnostics().filter((d) => /views\.rover\.reads\.boost/.test(d.message)).length;
  assert.equal(unread(), 1, JSON.stringify(core.diagnostics()));
  await inPlace(core, () => core.apply(declared));
  assert.equal(unread(), 0, JSON.stringify(core.diagnostics()));
  await inPlace(core, () => core.undo());
  assert.equal(unread(), 1);
  await inPlace(core, () => core.redo());
  assert.equal(unread(), 0);
});

test("what loading the packages found stands over a text put in force, as a new run and in place", async () => {
  // a package that does not load, which the workbench file comes to do without
  const packages = { ...surveyPackages(), broken: { "wb-package.json": "{" } };
  const core = await opened(REPEATED, packages);
  const ofBroken = () => core.diagnostics().filter((d) => d.source === "package broken").map((d) => d.text);
  const said = ofBroken();
  assert.ok(said.length > 0);
  assert.equal(core.run, null);
  assert.equal((await core.apply(`// one\n${REPEATED}`)).ok, true);
  assert.ok(core.run, "it builds on the packages that loaded");
  assert.deepEqual(ofBroken(), said);
  await inPlace(core, () => core.apply(`${COMMENTS}${REPEATED}`));
  assert.deepEqual(ofBroken(), said);
  assert.equal(coded(core, "S130")[0].line, REPEATED.slice(0, REPEATED.indexOf(".wire(page.out.drive")).split("\n").length + 3);
  // a refused Apply says why the text did not build, and changes nothing else of the list
  const before = core.diagnostics();
  const r = await core.apply(REPEATED.replace(".part(log)", ".part(nope)"));
  assert.deepEqual(r.diagnostics.map((d) => d.code), ["H005"]);
  assert.equal(coded(core, "H005").length, 1);
  assert.deepEqual(core.diagnostics().filter((d) => d.code !== "H005"), before);
});

// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// A person's drafts in the editor (editor-panel.js): several put in force as one step, none lost to an Apply, an Undo,
// a Redo or another open, and the view's heading naming the file in front. On a real Core over the survey and the lens
// bench; none a founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { textOf } from "../../../package/index.js";
import { lensPackage, surveyPackages, surveyGlue, SURVEY } from "./examples-fixture.js";
import { desk, marked, settle } from "./editor-desk-fixture.js";

const openSurvey = (over = {}) => async (core) => {
  const packages = surveyPackages();
  for (const [label, files] of Object.entries(over)) packages[label] = { ...packages[label], ...files };
  core.add({ packages, glue: { path: SURVEY.glue, text: surveyGlue() } });
  await core.open();
};
const surveyDesk = (over) => desk(openSurvey(over));
const LIB = ["rover", "rover.runtime.js"];
const TALLY = ["tally", "tally.runtime.js"];
const PROGRAM = [null, "workbench.js"];
const original = ([label, path]) => textOf(surveyPackages([label])[label][path]);
const noted = (t) => `${t}// a note\n`;
const faster = (t) => t.replace("const SPEED = 30", "const SPEED = 60");
const ALL = /^Apply all \d+ drafts$/;
const allButton = (d) => d.shownButtons().find((b) => ALL.test(b.textContent));
const draft = (d, file, change) => { d.pick(...file); d.type(change(d.area().value)); return d.area().value; };

test("with one draft the editor offers nothing new", async () => {
  const d = await surveyDesk();
  assert.equal(allButton(d), undefined);
  draft(d, PROGRAM, noted);
  assert.equal(allButton(d), undefined);
  draft(d, LIB, faster);
  d.pick(...PROGRAM);
  d.type(d.core.text);
  d.pick(...LIB);
  assert.equal(allButton(d), undefined, "the Program's draft was typed back");
});

test("with two drafts or more, any of them offers Apply all, which puts them in force as one step that one Undo takes back", async () => {
  const d = await surveyDesk();
  const before = d.core.text;
  const program = draft(d, PROGRAM, noted);
  const runtime = draft(d, LIB, faster);
  assert.equal(allButton(d).textContent, "Apply all 2 drafts");
  d.pick(...PROGRAM);
  assert.equal(allButton(d).textContent, "Apply all 2 drafts");
  draft(d, TALLY, noted);
  assert.equal(allButton(d).textContent, "Apply all 3 drafts");
  await d.press("Apply all 3 drafts");
  assert.equal(d.core.text, program);
  assert.equal(d.core.readPackageFile(...LIB).text, runtime);
  assert.equal(d.core.readPackageFile(...TALLY).text, noted(original(TALLY)));
  assert.deepEqual(marked(d), []);
  assert.equal(allButton(d), undefined);
  await d.press("Undo");
  assert.equal(d.core.text, before);
  assert.equal(d.core.readPackageFile(...LIB).text, original(LIB));
  assert.equal(d.core.canUndo, false);
  assert.equal(d.area().value, original(TALLY), "an applied draft follows the file again");
});

test("two packages that both fail to load are repaired from the editor", async () => {
  const d = await surveyDesk({ rover: { "rover.runtime.js": `${original(LIB)}\n)\n` }, tally: { "tally.runtime.js": `${original(TALLY)}\n)\n` } });
  assert.equal(d.core.status, "unbuilt");
  draft(d, LIB, () => original(LIB));
  draft(d, TALLY, () => original(TALLY));
  await d.press("Apply all 2 drafts");
  assert.equal(d.core.status, "running", d.core.diagnostics().map((x) => x.text).join("\n"));
  assert.deepEqual(marked(d), []);
});

test("a refused Apply all keeps every draft", async () => {
  const d = await surveyDesk();
  const program = draft(d, PROGRAM, noted);
  const broken = draft(d, LIB, (t) => `${t}\n)\n`);
  const run = d.core.run;
  await d.press("Apply all 2 drafts");
  assert.equal(d.core.run, run);
  assert.equal(d.area().value, broken);
  assert.deepEqual(marked(d), ["rover.runtime.js", "workbench.js"]);
  d.pick(...PROGRAM);
  assert.equal(d.area().value, program);
});

test("what a person types while an Apply all builds stays, as a draft on what they applied", async () => {
  const d = await surveyDesk();
  draft(d, PROGRAM, noted);
  const runtime = draft(d, LIB, faster);
  allButton(d).onclick();
  d.type(noted(runtime));
  await settle();
  assert.equal(d.core.readPackageFile(...LIB).text, runtime);
  assert.equal(d.area().value, noted(runtime));
  assert.doesNotMatch(d.text(), /changed under/);
  assert.deepEqual(marked(d), ["rover.runtime.js"]);
});

test("an Undo pressed while an Apply builds loses nothing typed since", async () => {
  const d = await surveyDesk();
  const first = draft(d, LIB, faster);
  d.button("Apply").onclick();
  d.type(noted(first));
  d.button("Undo").onclick();
  await settle();
  assert.equal(d.core.readPackageFile(...LIB).text, original(LIB));
  assert.ok(d.area().value.endsWith("// a note\n"), d.area().value.slice(-80));
  assert.deepEqual(marked(d), ["rover.runtime.js"]);
});

test("Undo and Redo of an Apply leave an unapplied draft of the same text, the Program's or a file's, as it was typed", async () => {
  const d = await surveyDesk();
  assert.equal((await d.core.apply(noted(d.core.text))).ok, true);
  const mine = draft(d, PROGRAM, (t) => t.replace("// a note", "// mine"));
  await d.press("Undo");
  assert.equal(d.area().value, mine);
  await d.press("Redo");
  assert.equal(d.area().value, mine);
});

test("opening the same workbench again keeps every draft, marked in the picker", async () => {
  const d = await surveyDesk();
  const program = draft(d, PROGRAM, noted);
  const runtime = draft(d, LIB, faster);
  await d.core.open();
  d.panel.build();
  assert.equal(d.area().value, program);
  assert.deepEqual(marked(d), ["rover.runtime.js", "workbench.js"]);
  assert.equal(allButton(d).textContent, "Apply all 2 drafts");
  d.pick(...LIB);
  assert.equal(d.area().value, runtime);
  await d.press("Apply");
  assert.equal(d.core.readPackageFile(...LIB).text, runtime);
});

test("another Program shows its own text, and each draft comes back with the file it was typed on", async () => {
  const d = await surveyDesk();
  const program = draft(d, PROGRAM, noted);
  const runtime = draft(d, LIB, faster);
  // a preset's page holds every package given, the survey's too
  d.core.add({ packages: { lens: lensPackage() } });
  await d.core.openPreset("lens", "examples/bench.js");
  d.panel.build();
  assert.equal(d.area().value, d.core.text);
  assert.deepEqual(marked(d), ["rover.runtime.js"]);
  await d.core.open();
  d.panel.build();
  assert.equal(d.area().value, program);
  assert.deepEqual(marked(d), ["rover.runtime.js", "workbench.js"]);
  d.pick(...LIB);
  assert.equal(d.area().value, runtime);
});

test("a draft is not put over a file that reads otherwise in the new open, and returns when the file it was typed on does", async () => {
  const d = await surveyDesk();
  const runtime = draft(d, LIB, faster);
  assert.equal((await d.core.applyFile(...LIB, noted(original(LIB)))).ok, true);
  // the draft, rebased onto the write, was typed on the new text
  const rebased = d.area().value;
  assert.notEqual(rebased, runtime);
  d.core.add({ packages: surveyPackages(["rover"]) });
  await d.core.open();
  d.panel.build();
  d.pick(...LIB);
  assert.equal(d.area().value, original(LIB));
  assert.deepEqual(marked(d), []);
  assert.equal((await d.core.applyFile(...LIB, noted(original(LIB)))).ok, true);
  await d.core.open();
  d.panel.build();
  d.pick(...LIB);
  assert.equal(d.area().value, rebased);
});

test("a draft the file had moved under is kept through another open of the file as it then read, with its note", async () => {
  const d = await surveyDesk();
  const mine = draft(d, LIB, (t) => t.replace("const SPEED = 30", "const SPEED = 90"));
  assert.equal((await d.core.applyFile(...LIB, faster(original(LIB)))).ok, true);
  assert.match(d.text(), /changed under this draft/);
  await d.core.open();
  d.panel.build();
  assert.deepEqual(marked(d), ["rover.runtime.js"]);
  d.pick(...LIB);
  assert.equal(d.area().value, mine);
  assert.match(d.text(), /changed under this draft/);
});

test("the view's heading names the file in front", async () => {
  const d = await surveyDesk();
  assert.equal(d.headings.at(-1), "workbench.js");
  d.pick(...LIB);
  assert.equal(d.headings.at(-1), "rover.runtime.js, package rover");
  d.pick("site", "wb-package.json");
  assert.equal(d.headings.at(-1), "wb-package.json, package site");
  d.pick(...PROGRAM);
  assert.equal(d.headings.at(-1), "workbench.js");
  d.pick(...LIB);
  d.panel.reveal({ file: "workbench.js", line: 1 });
  assert.equal(d.headings.at(-1), "workbench.js");
});

test("the heading of packages alone names their first file, and of nothing says so", async () => {
  const d = await desk(async (core) => { core.add({ packages: surveyPackages(["site"]) }); await core.open(); });
  assert.match(d.headings.at(-1), /, package site$/);
  const none = await desk(async (core) => { await core.open(); });
  assert.equal(none.headings.at(-1), "no workbench file");
});

// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// Several drafted files applied as one step (`applyDrafts`): package files, of one package or more, and the Program,
// all loaded and checked together or none taken, one history step. On the survey (stacked views driven with keys); not
// a founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../core.js";
import { createSession } from "../../page/host/session.js";
import { frames } from "../../page/fixtures/bench.js";
import { textOf } from "../../package/index.js";
import { env, surveyPackages, surveyGlue, SURVEY } from "../../page/host/test/examples-fixture.js";

async function survey(over = {}, glue = surveyGlue()) {
  const core = createCore({ env, requestFrame: frames().requestFrame, createSession });
  const packages = surveyPackages();
  for (const [label, files] of Object.entries(over)) packages[label] = { ...packages[label], ...files };
  core.add({ packages, glue: { path: SURVEY.glue, text: glue } });
  await core.open();
  return { core, packages, listed: (source) => core.diagnostics().filter((d) => d.source === source) };
}
const textAt = (d, label, path) => d.core.readPackageFile(label, path).text;
const original = (label, path) => textOf(surveyPackages([label])[label][path]);
const swap = (text, from, to) => { assert.ok(text.includes(from), `the file holds ${from}`); return text.replaceAll(from, to); };
const kept = (d) => ({ text: d.core.text, canUndo: d.core.canUndo, canRedo: d.core.canRedo, run: d.core.run, given: d.core.loaded.given, packages: d.core.loaded.packages });
const same = (a, b) => { for (const k of Object.keys(a)) assert.ok(a[k] === b[k], k); };
const said = (d) => d.listed("editor").map((x) => x.text).join("\n");
const file = (label, path, draft) => ({ label, path, draft });

/** A rename of the rover grammar's `field` that its dialect, its runtime and the workbench file must follow. */
const renamed = (d) => ({
  program: swap(d.core.text, ".field(", ".arena("),
  files: [
    file("rover", "rover.grammar.js", swap(textAt(d, "rover", "rover.grammar.js"), "        field: {", "        arena: {")),
    file("rover", "rover.dialect.js", swap(textAt(d, "rover", "rover.dialect.js"), "record.field", "record.arena")),
    file("rover", "rover.runtime.js", swap(textAt(d, "rover", "rover.runtime.js"), "record.field", "record.arena")),
  ],
});

const BROKEN = { rover: { "rover.runtime.js": `${original("rover", "rover.runtime.js")}\n)\n` }, tally: { "tally.runtime.js": `${original("tally", "tally.runtime.js")}\n)\n` } };
const FIXES = [file("rover", "rover.runtime.js", original("rover", "rover.runtime.js")), file("tally", "tally.runtime.js", original("tally", "tally.runtime.js"))];

test("two packages that both fail to load: one's fix alone is refused, saying to draft the other's too and apply them together", async () => {
  const d = await survey(BROKEN);
  assert.equal(d.core.status, "unbuilt");
  const was = kept(d);
  assert.equal((await d.core.applyFile(...Object.values(FIXES[0]))).ok, false);
  same(kept(d), was);
  assert.ok(d.listed("editor").some((x) => /package tally does not load either/.test(x.fix) && /Apply all/.test(x.fix)), said(d));
});

test("two packages that both fail to load are fixed in one step: their diagnostics go and the workbench runs", async () => {
  const d = await survey(BROKEN);
  const done = await d.core.applyDrafts({ files: FIXES });
  assert.equal(done.ok, true, said(d));
  assert.equal(d.core.status, "running");
  assert.deepEqual([...d.listed("package rover"), ...d.listed("package tally")], []);
  assert.equal(d.core.canUndo, true);
  // there is no Program built on the broken versions to go back to
  assert.equal((await d.core.undo()).ok, false);
  assert.equal(d.core.status, "running");
});

test("a change the packages and the Program only build with together is one step, and one Undo takes it all back", async () => {
  const d = await survey();
  const before = { text: d.core.text, given: d.core.loaded.given, run: d.core.run };
  const change = renamed(d);
  assert.equal((await d.core.apply(change.program)).ok, false, "the Program alone does not build");
  assert.equal((await d.core.applyFile(...Object.values(change.files[0]))).ok, false, "nor one file alone");
  const done = await d.core.applyDrafts(change);
  assert.equal(done.ok, true, said(d));
  assert.equal(done.changed, true);
  assert.equal(d.core.text, change.program);
  for (const f of change.files) assert.equal(textAt(d, f.label, f.path), f.draft, f.path);
  assert.notEqual(d.core.run, before.run);
  const warned = d.listed("editor").filter((x) => x.severity === "warning");
  assert.equal(warned.length, 1);
  for (const f of change.files) assert.ok(warned[0].message.includes(f.path), warned[0].message);
  assert.match(warned[0].message, /timeline restarted/);
  assert.equal((await d.core.undo()).ok, true, said(d));
  assert.equal(d.core.text, before.text);
  assert.equal(d.core.loaded.given, before.given);
  assert.equal(d.core.canUndo, false, "one step");
  assert.equal((await d.core.redo()).ok, true);
  assert.equal(d.core.text, change.program);
  assert.equal(textAt(d, "rover", "rover.grammar.js"), change.files[0].draft);
});

test("one bad draft among several takes none: nothing moves, and every package that does not load is said", async () => {
  const d = await survey();
  const was = kept(d);
  const change = renamed(d);
  const bad = [...change.files, file("tally", "tally.runtime.js", `${textAt(d, "tally", "tally.runtime.js")}\n)\n`), file("site", "site.runtime.js", `${textAt(d, "site", "site.runtime.js")}\n(\n`)];
  const done = await d.core.applyDrafts({ program: change.program, files: bad });
  assert.equal(done.ok, false);
  same(kept(d), was);
  assert.match(said(d), /tally\.runtime\.js/);
  assert.match(said(d), /site\.runtime\.js/);
  // the Program's half alone being wrong takes no package's version either
  assert.equal((await d.core.applyDrafts({ program: `${change.program}\n)`, files: change.files })).ok, false);
  same(kept(d), was);
});

test("a Program that does not build and a package that does not load are fixed together; each alone is refused", async () => {
  const d = await survey({ tally: BROKEN.tally }, swap(surveyGlue(), ".field(", ".fields("));
  assert.equal(d.core.status, "unbuilt");
  assert.equal((await d.core.applyFile(...Object.values(FIXES[1]))).ok, false);
  assert.equal((await d.core.apply(surveyGlue())).ok, false);
  const done = await d.core.applyDrafts({ program: surveyGlue(), files: [FIXES[1]] });
  assert.equal(done.ok, true, said(d));
  assert.equal(d.core.status, "running");
});

test("drafts that are the files' own texts are no step; a Program draft alone among them goes in place", async () => {
  const d = await survey();
  const was = kept(d);
  const unchanged = [file("rover", "rover.runtime.js", textAt(d, "rover", "rover.runtime.js"))];
  const none = await d.core.applyDrafts({ program: d.core.text, files: unchanged });
  assert.deepEqual([none.ok, none.changed], [true, false]);
  same(kept(d), was);
  const noted = `${d.core.text}// a note\n`;
  assert.equal((await d.core.applyDrafts({ program: noted, files: unchanged })).ok, true);
  assert.equal(d.core.text, noted);
  assert.equal(d.core.run, was.run, "no package changed, so the run stays");
  assert.equal(d.core.loaded.given, was.given);
});

test("a step of several drafts waiting when the timeline moves is dropped whole", async () => {
  const d = await survey();
  const was = kept(d);
  const asked = d.core.applyDrafts(renamed(d));
  d.core.run.scrub(0);
  const done = await asked;
  assert.equal(done.cause, "timeline");
  same(kept(d), was);
});

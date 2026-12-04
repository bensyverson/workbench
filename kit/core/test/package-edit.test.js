// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// Editing a package's files in the page (project/2026-12-03-package-edits-origin-reload-draft.md, stage 2): Apply makes
// a new in-memory version whose manifest the kit rehashes, loads it, builds the text against it and starts a new run;
// the history holds the text and each package's version together. On the gallery's Lens Bench (its glass catalog, a
// data file), the survey and the custom-element views (Grotesk's outline code and view file are in ../prerelease);
// none a founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createCore } from "../core.js";
import { runDeclared } from "../../page/host/action-run.js";
import { createSession } from "../../page/host/session.js";
import { frames } from "../../page/fixtures/bench.js";
import { hashText, textOf, bytesOf, readBundle, loadPackage, MANIFEST_PATH } from "../../package/index.js";
import { replayBuild } from "../load.js";
import { replay } from "../../run/index.js";
import { env, blobEnv, lensPackage, surveyPackages, surveyGlue, SURVEY, ROOT } from "../../page/host/test/examples-fixture.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";

const GALLERY = `${ROOT}examples/gallery`;
const gallery = (entry, name) => ({
  packages: { [name]: readPackageDir(`${GALLERY}/${entry}/${name}`) },
  glue: { path: "workbench.js", text: readFileSync(`${GALLERY}/${entry}/workbench.js`, "utf8") },
});

async function desk(given, o = {}) {
  const h = frames();
  const core = createCore({ env: o.env ?? env, requestFrame: h.requestFrame, createSession: o.createSession ?? createSession });
  const notices = [];
  core.subscribe((c) => notices.push(c));
  core.add(given);
  await core.open();
  let ms = 0;
  // the survey takes keys, so its run waits for the page to be unlocked
  const play = (n = 10) => { core.run.page.unlock(); for (let i = 0; i < n; i++) h.tick(ms += 40); };
  return { core, play, notices, listed: (source) => core.diagnostics().filter((d) => d.source === source) };
}
const lensbench = (o) => desk(gallery("lens-bench", "lensbench"), o);
const survey = (o) => desk({ packages: surveyPackages(), glue: { path: SURVEY.glue, text: surveyGlue() } }, o);

const read = (d, label, path) => d.core.readPackageFile(label, path);
const textAt = (d, label, path) => read(d, label, path).text;
const manifest = (d, label) => JSON.parse(textAt(d, label, MANIFEST_PATH));
const given = (d, label) => d.core.loaded.given[label];
const swap = (text, from, to) => { assert.ok(text.includes(from), `the file holds ${from}`); return text.replace(from, to); };
const kept = (d) => ({ text: d.core.text, canUndo: d.core.canUndo, canRedo: d.core.canRedo, run: d.core.run, given: d.core.loaded.given, packages: d.core.loaded.packages });
const same = (a, b) => { for (const k of Object.keys(a)) assert.equal(a[k], b[k], k); };
/** The lens bench's glass catalog with the Sonnar's first glass made denser. */
const denser = (d) => swap(textAt(d, "lensbench", "glasses.csv"), "619605,", "619605,") .replace(/^(619605,[^,]*),[^,]*,/m, "$1,1.7,");
const efl = (d) => d.core.run.page.run.state("sonnar").efl;

test("a data file edit loads a new version with its hash written by the kit, and starts a new run that says so", async () => {
  const d = await lensbench();
  const before = { run: d.core.run, manifest: manifest(d, "lensbench"), efl: efl(d) };
  const draft = denser(d);
  const done = await d.core.applyFile("lensbench", "glasses.csv", draft);
  assert.equal(done.ok, true, JSON.stringify(done.diagnostics));
  assert.equal(done.changed, true);
  assert.notEqual(d.core.run, before.run);
  assert.notEqual(efl(d), before.efl, "the run is made of the edited catalog");
  assert.equal(textAt(d, "lensbench", "glasses.csv"), draft);
  const now = manifest(d, "lensbench");
  assert.equal(now.files["glasses.csv"], await hashText(draft));
  assert.deepEqual({ ...now.files, "glasses.csv": 0 }, { ...before.manifest.files, "glasses.csv": 0 }, "no other hash moved");
  assert.deepEqual({ ...now, files: 0 }, { ...before.manifest, files: 0 });
  assert.equal(d.core.canUndo, true);
  const said = d.listed("editor");
  assert.equal(said.length, 1);
  assert.deepEqual([said[0].code, said[0].severity], ["LOAD", "warning"]);
  assert.match(said[0].message, /lensbench.*glasses\.csv.*new run.*timeline restarted/);
});

test("Undo puts back exactly the bytes that were, Redo the edited ones, each a new run", async () => {
  const d = await lensbench();
  const first = given(d, "lensbench"), was = efl(d);
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", denser(d))).ok, true);
  const second = given(d, "lensbench"), edited = d.core.run, now = efl(d);
  assert.equal((await d.core.undo()).ok, true);
  assert.notEqual(d.core.run, edited);
  assert.equal(efl(d), was);
  for (const path of ["glasses.csv", MANIFEST_PATH]) assert.deepEqual(bytesOf(given(d, "lensbench")[path]), bytesOf(first[path]), path);
  assert.equal((await d.core.redo()).ok, true);
  assert.equal(efl(d), now);
  for (const path of ["glasses.csv", MANIFEST_PATH]) assert.deepEqual(bytesOf(given(d, "lensbench")[path]), bytesOf(second[path]), path);
});

test("a manifest's origin is kept through the rehash, and none is added", async () => {
  const g = gallery("lens-bench", "lensbench");
  const m = JSON.parse(textOf(g.packages.lensbench[MANIFEST_PATH]));
  const origin = [{ source: "elsewhere", name: "lensbench", version: "0.3.0", license: null, files: { ...m.files } }];
  g.packages.lensbench[MANIFEST_PATH] = JSON.stringify({ ...m, origin }, null, 2);
  const d = await desk(g);
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", denser(d))).ok, true);
  assert.deepEqual(manifest(d, "lensbench").origin, origin);
  const plain = await lensbench();
  assert.equal((await plain.core.applyFile("lensbench", "glasses.csv", denser(plain))).ok, true);
  assert.equal("origin" in manifest(plain, "lensbench"), false);
});

test("a version that does not load is refused with its diagnostics, and nothing moves", async () => {
  const d = await lensbench();
  const was = kept(d), bytes = textAt(d, "lensbench", "lensbench.runtime.js"), load = d.listed("package lensbench").length;
  const done = await d.core.applyFile("lensbench", "lensbench.runtime.js", `${bytes}\nthis is not javascript (\n`);
  assert.equal(done.ok, false);
  same(kept(d), was);
  assert.equal(textAt(d, "lensbench", "lensbench.runtime.js"), bytes);
  assert.equal(d.listed("package lensbench").length, load, "the load slot describes the version in force");
  const said = d.listed("editor");
  assert.ok(said.length >= 1 && said.every((x) => x.severity === "error"));
  assert.ok(said.some((x) => /K0\d\d/.test(x.text) && /lensbench\.runtime\.js/.test(x.message)), said.map((x) => x.text).join("\n"));
});

test("a version the text does not build against is refused, and nothing moves", async () => {
  const d = await survey();
  const was = kept(d);
  // the workbench file calls .field, which this grammar no longer has
  const done = await d.core.applyFile("rover", "rover.grammar.js", swap(textAt(d, "rover", "rover.grammar.js"), "        field: {", "        arena: {"));
  assert.equal(done.ok, false);
  same(kept(d), was);
  assert.ok(d.listed("editor").some((x) => /rover\.grammar\.js.*does not build.*field/s.test(x.message)), d.listed("editor").map((x) => x.text).join("\n"));
  assert.ok(d.listed("editor").some((x) => /^correct the draft and Apply it again; .*Apply all/.test(x.fix)), "a refusal that is the draft's keeps its advice");
});

test("a version whose part cannot start, or whose run cannot be made, is refused and nothing moves", async () => {
  let fail = false;
  const d = await survey({ createSession: (...a) => { if (fail) throw new Error("no room for a run"); return createSession(...a); } });
  const runtime = textAt(d, "rover", "rover.runtime.js");
  const was = kept(d);
  const done = await d.core.applyFile("rover", "rover.runtime.js", swap(runtime, "init: (record) => {", 'init: (record) => {\n    throw new Error("the fuse blew");'));
  assert.equal(done.ok, false);
  same(kept(d), was);
  assert.ok(d.listed("editor").some((x) => /the fuse blew/.test(x.message)), d.listed("editor").map((x) => x.text).join("\n"));
  fail = true;
  assert.equal((await d.core.applyFile("rover", "rover.runtime.js", swap(runtime, "const SPEED = 30", "const SPEED = 60"))).ok, false);
  same(kept(d), was);
  assert.ok(d.listed("editor").some((x) => /no room for a run/.test(x.message)));
});

test("the manifest, and a file the package does not hold, are not edited", async () => {
  const d = await lensbench();
  assert.match(read(d, "lensbench", MANIFEST_PATH).locked, /manifest/);
  assert.equal(read(d, "lensbench", "glasses.csv").locked, undefined);
  const was = kept(d);
  for (const [label, path] of [["lensbench", MANIFEST_PATH], ["lensbench", "nothing.js"], ["nowhere", "glasses.csv"]]) assert.equal((await d.core.applyFile(label, path, "{}")).ok, false, path);
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", "a\0b")).ok, false, "text that would read as binary");
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", "x".repeat(200_001))).ok, false, "too large to be edited again");
  same(kept(d), was);
  assert.equal(d.listed("editor").length, 5);
});

test("binary and large files are read only, and packages alone, with no Program, are not edited", async () => {
  const files = lensPackage();
  const m = JSON.parse(textOf(files[MANIFEST_PATH]));
  const photo = new Uint8Array([0xff, 0, 0x81]);
  m.files["photo.bin"] = await hashText(photo);
  const d = await desk({ packages: { lens: { ...files, "photo.bin": photo, [MANIFEST_PATH]: JSON.stringify(m) } } });
  assert.match(read(d, "lens", "lens.runtime.js").locked, /Program/);
  assert.equal((await d.core.applyFile("lens", "lens.runtime.js", "x")).ok, false);
  await d.core.openPreset("lens", "examples/bench.js");
  assert.equal(read(d, "lens", "photo.bin").state, "binary");
  assert.equal((await d.core.applyFile("lens", "photo.bin", "text now")).ok, false);
});

test("the unchanged text is no step and no new run; CRLF line endings and a byte order mark are kept", async () => {
  const g = gallery("lens-bench", "lensbench");
  const m = JSON.parse(textOf(g.packages.lensbench[MANIFEST_PATH]));
  const crlf = `﻿${textOf(g.packages.lensbench["glasses.csv"]).replace(/\n/g, "\r\n")}`;
  g.packages.lensbench["glasses.csv"] = new TextEncoder().encode(crlf);
  m.files["glasses.csv"] = await hashText(crlf);
  g.packages.lensbench[MANIFEST_PATH] = JSON.stringify(m, null, 2);
  const d = await desk(g);
  const run = d.core.run, lf = crlf.replace(/\r\n/g, "\n");
  const nothing = await d.core.applyFile("lensbench", "glasses.csv", lf);
  assert.deepEqual([nothing.ok, nothing.changed, d.core.run, d.core.canUndo], [true, false, run, false]);
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", lf.replace(/^(619605,[^,]*),[^,]*,/m, "$1,1.7,"))).ok, true);
  assert.equal(textAt(d, "lensbench", "glasses.csv"), crlf.replace(/^(619605,[^,]*),[^,]*,/m, "$1,1.7,"));
});

test("one history: Program edits and package versions move together under Undo and Redo, in place where the packages stay", async () => {
  const d = await lensbench();
  const t0 = d.core.text, g0 = given(d, "lensbench");
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", denser(d))).ok, true);
  const g1 = given(d, "lensbench"), run1 = d.core.run;
  const t1 = swap(t0, "radius: 57.0", "radius: 58.0");
  assert.equal((await d.core.apply(t1)).ok, true);
  assert.equal(d.core.run, run1, "a text edit goes in place on the new version");
  assert.equal(given(d, "lensbench"), g1);
  assert.equal((await d.core.undo()).ok, true);
  assert.deepEqual([d.core.text, d.core.run === run1, given(d, "lensbench") === g1], [t0, true, true]);
  assert.equal((await d.core.undo()).ok, true);
  assert.deepEqual([d.core.text, d.core.run === run1, given(d, "lensbench") === g0, d.core.canUndo], [t0, false, true, false]);
  assert.equal((await d.core.redo()).ok, true);
  assert.deepEqual([d.core.text, given(d, "lensbench") === g1], [t0, true]);
  assert.equal((await d.core.redo()).ok, true);
  assert.deepEqual([d.core.text, given(d, "lensbench") === g1], [t1, true]);
});

test("a package edit between two text edits: Undo walks back through both versions, and the run's log replays", async () => {
  const d = await survey();
  d.play(3);
  const t0 = d.core.text, t1 = swap(t0, '"reach", { value: 6', '"reach", { value: 7');
  assert.equal((await d.core.apply(t1)).ok, true);
  const g0 = given(d, "rover");
  assert.equal((await d.core.applyFile("rover", "rover.runtime.js", swap(textAt(d, "rover", "rover.runtime.js"), "const SPEED = 30", "const SPEED = 60"))).ok, true);
  const g1 = given(d, "rover"), initial = d.core.loaded;
  assert.equal(d.core.text, t1, "the Program is the person's still");
  d.play(5);
  const t2 = swap(t1, "at: [20, 50]", "at: [25, 50]");
  assert.equal((await d.core.apply(t2)).ok, true);
  d.play(5);
  const record = JSON.parse(JSON.stringify(d.core.run.page.run.record()));
  const build = await replayBuild(initial, record.log, env);
  const r = replay(initial.composed, { runtimes: initial.runtimes, packages: initial.packages.map((p) => p.loaded), ...(build ? { build } : {}) }, record);
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  // a scrub within the new run moves the text; the package version is the run's
  const moment = d.core.run.page.run.seconds;
  assert.ok(moment > 0.2, String(moment));
  d.core.run.scrub(0);
  assert.deepEqual([d.core.text, given(d, "rover") === g1, d.core.canUndo], [t1, true, true]);
  assert.ok(d.core.run.page.run.seconds < moment);
  d.core.run.resume();
  d.play(20);
  assert.equal(d.core.text, t2);
  assert.equal((await d.core.undo()).ok, true);
  assert.deepEqual([d.core.text, given(d, "rover") === g1], [t1, true]);
  assert.equal((await d.core.undo()).ok, true);
  assert.deepEqual([d.core.text, given(d, "rover") === g0], [t1, true]);
  assert.equal((await d.core.undo()).ok, true);
  assert.deepEqual([d.core.text, given(d, "rover") === g0], [t0, true]);
});

/** An env whose imports wait while `held`. */
function gated() {
  const g = { held: false, waiting: [], release: () => { g.held = false; for (const go of g.waiting.splice(0)) go(); } };
  g.env = { ...env, importUrl: async (url) => { if (g.held) await new Promise((r) => g.waiting.push(r)); return env.importUrl(url); } };
  return g;
}
const settle = async () => { for (let i = 0; i < 20; i++) await new Promise((r) => setTimeout(r, 0)); };

test("a scrub drops a package apply still waiting, and lists it", async () => {
  const g = gated();
  const d = await survey({ env: g.env });
  d.play(5);
  const was = kept(d);
  g.held = true;
  const asked = d.core.applyFile("rover", "rover.runtime.js", swap(textAt(d, "rover", "rover.runtime.js"), "const SPEED = 30", "const SPEED = 60"));
  await settle();
  d.core.run.scrub(0.1);
  g.release();
  const done = await asked;
  assert.deepEqual([done.ok, done.cause], [false, "timeline"]);
  same(kept(d), was);
  assert.ok(d.listed("editor").some((x) => x.code === "H012" && /timeline moved before.*rover\.runtime\.js/.test(x.message)));
});

test("a package apply for a workbench replaced while it loaded reaches nothing, the next open included", async () => {
  const g = gated();
  const d = await survey({ env: g.env });
  const original = textAt(d, "rover", "rover.runtime.js");
  g.held = true;
  const asked = d.core.applyFile("rover", "rover.runtime.js", swap(original, "const SPEED = 30", "const SPEED = 60"));
  await settle();
  g.held = false;
  await d.core.open();
  g.release();
  assert.equal((await asked).ok, false);
  assert.equal(textAt(d, "rover", "rover.runtime.js"), original);
  assert.deepEqual(d.listed("editor"), []);
  await d.core.open();
  assert.equal(textAt(d, "rover", "rover.runtime.js"), original);
});

test("package applies and Program writes take turns", async () => {
  const d = await survey();
  const t1 = swap(d.core.text, '"reach", { value: 6', '"reach", { value: 7');
  const speed = swap(textAt(d, "rover", "rover.runtime.js"), "const SPEED = 30", "const SPEED = 60");
  const site = `${textAt(d, "site", "LICENSE")}\nedited\n`;
  const results = await Promise.all([d.core.applyFile("rover", "rover.runtime.js", speed), d.core.apply(t1), d.core.applyFile("site", "LICENSE", site)]);
  assert.deepEqual(results.map((r) => r.ok), [true, true, true]);
  assert.deepEqual([d.core.text, textAt(d, "rover", "rover.runtime.js"), textAt(d, "site", "LICENSE")], [t1, speed, site]);
});

test("the edited version is what the page's presets and a new open use, until the package is given again", async () => {
  const d = await survey();
  const speed = swap(textAt(d, "rover", "rover.runtime.js"), "const SPEED = 30", "const SPEED = 60");
  assert.equal((await d.core.applyFile("rover", "rover.runtime.js", speed)).ok, true);
  await d.core.openPreset("rover", d.core.loaded.packages.find((p) => p.name === "rover").loaded.examples[0]);
  assert.equal(textAt(d, "rover", "rover.runtime.js"), speed);
  await d.core.open();
  assert.equal(textAt(d, "rover", "rover.runtime.js"), speed);
  assert.equal(d.core.canUndo, false, "a new workbench has a new history");
  d.core.add({ packages: surveyPackages(["rover"]) });
  await d.core.open();
  assert.notEqual(textAt(d, "rover", "rover.runtime.js"), speed);
});

test("a preset: editing the package's code rebuilds the Program, and the package's copy of the example is not the Program", async () => {
  const d = await desk({ packages: { lens: lensPackage() } });
  await d.core.openPreset("lens", "examples/bench.js");
  const program = d.core.text;
  const copy = `${textAt(d, "lens", "examples/bench.js")}\n// the package's copy\n`;
  assert.equal((await d.core.applyFile("lens", "examples/bench.js", copy)).ok, true);
  assert.equal(d.core.text, program);
  assert.equal((await d.core.apply(`${program}\n// the Program's\n`)).ok, true);
  assert.equal(textAt(d, "lens", "examples/bench.js"), copy);
});

test("test results are of the versions in force: a version change drops them, a running run's included", async () => {
  const d = await lensbench();
  await d.core.runTests();
  assert.equal(d.core.tests.packages.length, 1);
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", denser(d))).ok, true);
  assert.deepEqual(d.core.tests, { running: false, progress: 0, packages: [] });
  const running = d.core.runTests();
  assert.equal((await d.core.undo()).ok, true);
  await running;
  assert.deepEqual(d.core.tests, { running: false, progress: 0, packages: [] });
  await d.core.runTests();
  assert.equal((await d.core.apply(swap(d.core.text, "radius: 57.0", "radius: 58.0"))).ok, true);
  assert.equal(d.core.tests.packages.length, 1, "a text edit keeps them");
});

test("a package that did not load can be fixed in the page: its diagnostics go and the workbench runs", async () => {
  const g = { packages: surveyPackages(), glue: { path: SURVEY.glue, text: surveyGlue() } };
  const good = textOf(g.packages.rover["rover.runtime.js"]);
  g.packages.rover = { ...g.packages.rover, "rover.runtime.js": `${good}\n)\n` };
  const d = await desk(g);
  assert.equal(d.core.status, "unbuilt");
  assert.ok(d.listed("package rover").length > 0);
  assert.equal((await d.core.applyFile("rover", "rover.runtime.js", good)).ok, true, JSON.stringify(d.listed("editor")));
  assert.equal(d.core.status, "running");
  assert.deepEqual(d.listed("package rover"), []);
});

test("two labels over the same files stay distinct: an edit changes only the label edited", async () => {
  const shared = lensPackage();
  const d = await desk({ packages: { lens: shared, "lens-copy": shared }, glue: { path: "workbench.js", text: 'import { workbench } from "kit/workbench";\nimport { lens } from "lens";\nexport default () => workbench("w").part(lens("a")).show("controls");\n' } });
  const was = textAt(d, "lens", "LICENSE");
  assert.equal((await d.core.applyFile("lens-copy", "LICENSE", `${was}\nmine\n`)).ok, true, JSON.stringify(d.listed("editor")));
  assert.deepEqual([textAt(d, "lens", "LICENSE"), textAt(d, "lens-copy", "LICENSE")], [was, `${was}\nmine\n`]);
  assert.equal(given(d, "lens"), shared);
});

test("a package is downloaded as the bundle an upload reads, with the versions in force", async () => {
  const d = await lensbench();
  const draft = denser(d);
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", draft)).ok, true);
  const file = d.core.packageBundle("lensbench");
  assert.deepEqual([file.name, file.type], ["lensbench.bundle.json", "application/json"]);
  const { files, diagnostics } = readBundle(textOf(file.bytes));
  assert.deepEqual(diagnostics, []);
  assert.deepEqual(Object.keys(files).sort(), Object.keys(given(d, "lensbench")).sort());
  for (const [path, content] of Object.entries(files)) assert.deepEqual(bytesOf(content), bytesOf(given(d, "lensbench")[path]), path);
  assert.equal(files["glasses.csv"], draft, "text goes as text");
  const loaded = await loadPackage(files, { importModule: (p) => env.importUrl(d.core.loaded.packages[0].urls.get(p)) });
  assert.deepEqual(loaded.diagnostics, []);
  assert.equal(d.core.packageBundle("nowhere"), null);
});

/** The lens bench with a runtime that parses its glass catalog once and keeps it for as long as its module lives. */
async function memoBench(env) {
  const g = gallery("lens-bench", "lensbench");
  const files = g.packages.lensbench;
  const runtime = `${swap(textOf(files["lensbench.runtime.js"]), "const catalog = parseCatalog(ctx.files.glasses);", "const catalog = (parsed ??= parseCatalog(ctx.files.glasses));")}\nlet parsed;\n`;
  const m = JSON.parse(textOf(files[MANIFEST_PATH]));
  m.files["lensbench.runtime.js"] = await hashText(runtime);
  g.packages.lensbench = { ...files, "lensbench.runtime.js": runtime, [MANIFEST_PATH]: JSON.stringify(m, null, 2) };
  return desk(g, { env });
}
const sonnar = (d) => JSON.parse(JSON.stringify(d.core.run.page.run.state("sonnar")));

test("a data file edit leaves no module state of the old file: the new run is a fresh load's, and Undo goes back to the earlier version's modules", async () => {
  const env = blobEnv();
  const d = await memoBench(env);
  const first = sonnar(d), firstUrls = d.core.loaded.packages[0].urls;
  assert.equal((await d.core.applyFile("lensbench", "glasses.csv", denser(d))).ok, true);
  const edited = sonnar(d), editedUrls = d.core.loaded.packages[0].urls;
  const fresh = await desk({ packages: { lensbench: given(d, "lensbench") }, glue: gallery("lens-bench", "lensbench").glue }, { env });
  assert.deepEqual(edited, sonnar(fresh));
  assert.notEqual(edited.efl, first.efl);
  assert.equal((await d.core.undo()).ok, true);
  assert.equal(d.core.loaded.packages[0].urls, firstUrls);
  assert.deepEqual(sonnar(d), first);
  assert.equal((await d.core.redo()).ok, true);
  assert.equal(d.core.loaded.packages[0].urls, editedUrls);
  assert.deepEqual(sonnar(d), edited);
});

const views = () => ({ packages: { dots: readPackageDir(`${ROOT}examples/views/dots`), badge: readPackageDir(`${ROOT}examples/views/badge`) }, glue: { path: "workbench.js", text: readFileSync(`${ROOT}examples/views/workbench.js`, "utf8") } });

test("custom elements: what an element's module imports keeps its URL with it, and every other module gets a new one", async () => {
  const g = views();
  const { dots } = g.packages;
  const field = `import { INK } from "./dots-ink.js";\n${textOf(dots["dots-field.js"])}\nexport const ink = INK;\n`;
  const ink = 'export const INK = "#000";\n';
  const m = JSON.parse(textOf(dots[MANIFEST_PATH]));
  m.files["dots-field.js"] = await hashText(field);
  m.files["dots-ink.js"] = await hashText(ink);
  m.lib = [...(m.lib ?? []), "dots-ink.js"];
  g.packages.dots = { ...dots, "dots-field.js": field, "dots-ink.js": ink, [MANIFEST_PATH]: JSON.stringify(m, null, 2) };
  const d = await desk(g, { env: blobEnv() });
  assert.equal(d.core.status, "running", d.core.diagnostics().map((x) => x.text).join("\n"));
  const urls = () => d.core.loaded.packages.find((x) => x.name === "dots").urls;
  const was = urls();
  assert.equal((await d.core.applyFile("dots", "dots.runtime.js", `${textAt(d, "dots", "dots.runtime.js")}\n// edited\n`)).ok, true, JSON.stringify(d.listed("editor")));
  for (const path of ["dots-field.js", "dots-table.js", "dots-ink.js"]) assert.equal(urls().get(path), was.get(path), path);
  for (const path of ["dots.dialect.js", "dots.grammar.js", "dots.runtime.js", "dots.ui.js"]) assert.notEqual(urls().get(path), was.get(path), path);
  assert.deepEqual(d.listed("editor").filter((x) => x.code === "H015"), []);
  assert.equal((await d.core.applyFile("dots", "dots-ink.js", 'export const INK = "#111";\n')).ok, true);
  assert.notEqual(urls().get("dots-field.js"), was.get("dots-field.js"));
  assert.equal(urls().get("dots-table.js"), was.get("dots-table.js"));
  assert.equal(d.listed("editor").filter((x) => x.code === "H015").length, 1);
});

test("custom elements: a module the edit does not reach keeps its URL, and an edit of an element's module says the page keeps the first", async () => {
  const d = await desk(views(), { env: blobEnv() });
  const url = (p) => d.core.loaded.packages.find((x) => x.name === "dots").urls.get(p);
  const first = url("dots-field.js");
  const runtime = `${textAt(d, "dots", "dots.runtime.js")}\n// edited\n`;
  assert.equal((await d.core.applyFile("dots", "dots.runtime.js", runtime)).ok, true);
  assert.equal(url("dots-field.js"), first);
  assert.deepEqual(d.listed("editor").filter((x) => x.code === "H015"), []);
  const field = textAt(d, "dots", "dots-field.js");
  assert.equal((await d.core.applyFile("dots", "dots-field.js", `${field}\n// edited\n`)).ok, true);
  assert.notEqual(url("dots-field.js"), first);
  const said = d.listed("editor").filter((x) => x.code === "H015");
  assert.equal(said.length, 1);
  assert.match(said[0].message, /dots-field\.js.*once/);
  // the text of before is the module of before
  assert.equal((await d.core.applyFile("dots", "dots-field.js", field)).ok, true);
  assert.equal(url("dots-field.js"), first);
  assert.equal(d.listed("editor").filter((x) => x.code === "H015").length, 1);
});

test("custom elements: an edit that makes an element's module reach the grammar is refused, and later UI edits and Undo leave each version's own UI in force", async () => {
  const d = await desk(views(), { env: blobEnv() });
  const was = kept(d);
  const done = await d.core.applyFile("dots", "dots-table.js", `import "./dots.grammar.js";\n${textAt(d, "dots", "dots-table.js")}`);
  assert.equal(done.ok, false);
  same(kept(d), was);
  assert.ok(d.listed("editor").some((x) => /K022/.test(x.text) && /dots-table\.js imports dots\.grammar\.js/.test(x.message)), d.listed("editor").map((x) => x.text).join("\n"));
  const ui = textAt(d, "dots", "dots.ui.js");
  const renamed = swap(swap(ui, "    table: {", "    grid: {"), '"field", "table"', '"field", "grid"');
  assert.equal((await d.core.applyFile("dots", "dots.ui.js", renamed)).ok, false, "the workbench file places the view by its old name");
  assert.equal((await d.core.apply(`${d.core.text}// a note\n`)).ok, true, JSON.stringify(d.listed("editor")));
  const labels = () => JSON.stringify(d.core.loaded.composed.layout).match(/"label":"[^"]*"/g).join(" ");
  const first = labels();
  assert.equal((await d.core.applyFile("dots", "dots.ui.js", swap(ui, 'label: "Table"', 'label: "Rows"'))).ok, true);
  assert.notEqual(labels(), first);
  assert.equal((await d.core.undo()).ok, true);
  assert.equal((await d.core.apply(`${d.core.text}// another\n`)).ok, true);
  assert.equal(labels(), first);
});

const urlsOf = (d, name) => d.core.loaded.packages.find((x) => x.name === name).urls;
/** Whether two loads gave a module one URL: a bare equal would print both modules. */
const kin = (a, b, path) => a.get(path) === b.get(path);

test("custom elements: another open on the same page gives an unchanged element's module its URL again, a preset's too, and every other module a new one", async () => {
  const d = await desk(views(), { env: blobEnv() });
  const first = urlsOf(d, "dots"), badge = urlsOf(d, "badge");
  for (const reopen of [() => d.core.open(), () => d.core.openPreset("dots", "examples/two.js")]) {
    await reopen();
    assert.equal(d.core.status, "running", d.core.diagnostics().map((x) => x.text).join("\n"));
    for (const path of ["dots-field.js", "dots-table.js"]) assert.ok(kin(urlsOf(d, "dots"), first, path), path);
    for (const path of ["dots.grammar.js", "dots.ui.js", "dots.runtime.js"]) assert.ok(!kin(urlsOf(d, "dots"), first, path), path);
  }
  await d.core.open();
  assert.ok(kin(urlsOf(d, "badge"), badge, "badge-label.js"));
});

test("custom elements: a package given again with a changed element module gets a new URL for that one alone, and the earlier files their earlier URL", async () => {
  const given = views();
  const env = blobEnv();
  const d = await desk(given, { env });
  const first = urlsOf(d, "dots");
  const { dots } = given.packages;
  const table = `${textOf(dots["dots-table.js"])}\n// another\n`;
  const m = JSON.parse(textOf(dots[MANIFEST_PATH]));
  m.files["dots-table.js"] = await hashText(table);
  d.core.add({ packages: { dots: { ...dots, "dots-table.js": table, [MANIFEST_PATH]: JSON.stringify(m) } } });
  await d.core.open();
  const second = urlsOf(d, "dots");
  assert.ok(!kin(second, first, "dots-table.js"));
  assert.ok(kin(second, first, "dots-field.js"));
  d.core.add({ packages: { dots } });
  await d.core.open();
  assert.ok(kin(urlsOf(d, "dots"), first, "dots-table.js"));
  // another page's loader has defined nothing
  const another = blobEnv();
  const other = await desk(views(), { env: { ...another, makeUrl: (text) => another.makeUrl(`${text}\n//another page`) } });
  assert.ok(!kin(urlsOf(other, "dots"), first, "dots-table.js"));
});

test("an action still running when a package changes writes nothing", async () => {
  const d = await lensbench();
  let edit;
  const importModule = async () => ({ go: async () => { await edit; return [{ to: "param.fnumber", value: 4 }]; } });
  const loaded = d.core.loaded;
  const action = { id: "a", part: "sonnar", pkg: "lensbench", name: "optimize", gives: "edits", module: "./actions.js", export: "go" };
  const before = d.core.text;
  edit = d.core.applyFile("lensbench", "glasses.csv", denser(d));
  const line = await runDeclared(action, { core: d.core, importModule, downloads: null, link: () => {} });
  assert.equal((await edit).ok, true);
  assert.equal(d.core.loaded === loaded, false);
  assert.equal(line.kind, "error");
  assert.match(line.text, /package/);
  assert.equal(d.core.text, before);
});

for (const [what, ask] of [["Apply", (d, draft) => d.core.applyFile("rover", "rover.runtime.js", draft)], ["Undo", (d) => d.core.undo()]]) {
  test(`a package ${what} that would land while another workbench loads is refused and listed, and what opens is what stood`, async () => {
    const g = gated();
    const d = await survey({ env: g.env });
    const original = textAt(d, "rover", "rover.runtime.js");
    const speed = swap(original, "const SPEED = 30", "const SPEED = 60");
    if (what === "Undo") assert.equal((await d.core.applyFile("rover", "rover.runtime.js", speed)).ok, true);
    const stood = textAt(d, "rover", "rover.runtime.js");
    g.held = true;
    const asked = ask(d, speed);
    await settle();
    const first = g.waiting.splice(0);
    const opening = d.core.open();
    await settle();
    const second = g.waiting.splice(0);
    g.held = false;
    for (const go of first) go();
    const done = await asked;
    for (const go of second) go();
    await opening;
    assert.equal(done.ok, false);
    assert.equal(textAt(d, "rover", "rover.runtime.js"), stood);
    assert.ok(d.listed("editor").some((x) => x.code === "H012" && /another workbench is being opened/.test(x.message)), d.listed("editor").map((x) => x.text).join("\n"));
    // nothing is wrong with the draft: the advice is to wait, and no text is blamed
    const said = d.listed("editor").find((x) => /another workbench is being opened/.test(x.message));
    // the advice is one a person can follow after an open that succeeds, which starts a new history, or one that fails
    assert.match(said.fix, what === "Apply" ? /^once the open finishes, Apply again: the editor keeps the draft/ : /^if the open fails, try again.*new history/);
    assert.doesNotMatch(said.text, /does not build|cannot be put in force|edit the text/);
    await d.core.open();
    assert.equal(textAt(d, "rover", "rover.runtime.js"), stood, "nor does a later open take it up");
    assert.equal((await d.core.applyFile("rover", "rover.runtime.js", `${stood}// after\n`)).ok, true, "once it is open, an Apply goes through");
  });
}

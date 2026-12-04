// @ts-nocheck: loaded workbenches are generated, which TypeScript cannot follow here.
// The source files of what is loaded (package-files.js): each package's listed files, by package, as text a person can
// read, or said to be binary, too large or missing. On the survey (three packages and a tool), the lens bench as a
// preset, and packages planted in memory; none a founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../core.js";
import { packageFiles, readPackageFile, FILE_ROLE, FILE_STATE, MAX_SHOWN_BYTES } from "../package-files.js";
import { loadPackagesOnly } from "../load.js";
import { textOf } from "../../package/index.js";
import { createSession } from "../../page/host/session.js";
import { frames } from "../../page/fixtures/bench.js";
import { env, lensPackage, surveyPackages, surveyGlue, SURVEY } from "../../page/host/test/examples-fixture.js";

const desk = () => createCore({ env, requestFrame: frames().requestFrame, createSession });
const text = (c) => textOf(c);
const manifestOf = (files) => JSON.parse(textOf(files["wb-package.json"]));
const bytes = (s) => new TextEncoder().encode(s);

async function surveyCore() {
  const core = desk();
  core.add({ packages: surveyPackages(), glue: { path: SURVEY.glue, text: surveyGlue() } });
  await core.open();
  return core;
}

test("every package of a workbench lists every file its manifest lists, and the manifest, under the package's name", async () => {
  const core = await surveyCore();
  const given = surveyPackages();
  const listed = core.packageFiles();
  assert.deepEqual(listed.map((p) => [p.label, p.name]), [["site", "site"], ["rover", "rover"], ["tally", "tally"], ["diagnostics", "diagnostics"]]);
  for (const p of listed) assert.deepEqual(p.files.map((f) => f.path).sort(), [...Object.keys(manifestOf(given[p.label]).files), "wb-package.json"].sort(), p.label);
});

test("a file says what the manifest makes of it, in a fixed order: the entries, modules, libraries, other files, examples, the manifest", async () => {
  const core = await surveyCore();
  for (const p of core.packageFiles()) {
    const m = manifestOf(surveyPackages()[p.label]);
    const role = Object.fromEntries(p.files.map((f) => [f.path, f.role]));
    assert.equal(role["wb-package.json"], FILE_ROLE.MANIFEST);
    for (const [entry, want] of [["dialect", FILE_ROLE.DIALECT], ["grammar", FILE_ROLE.GRAMMAR], ["ui", FILE_ROLE.UI], ["runtime", FILE_ROLE.RUNTIME], ["tool", FILE_ROLE.TOOL]]) if (m.entry[entry]) assert.equal(role[m.entry[entry]], want, `${p.label} ${entry}`);
    for (const path of m.modules ?? []) assert.equal(role[path], FILE_ROLE.MODULE, path);
    for (const path of m.examples ?? []) assert.equal(role[path], FILE_ROLE.EXAMPLE, path);
  }
  const roles = core.packageFiles().find((p) => p.name === "site").files.map((f) => f.role);
  const order = Object.values(FILE_ROLE);
  assert.deepEqual(roles, [...roles].sort((a, b) => order.indexOf(a) - order.indexOf(b)));
  assert.equal(roles.at(-1), FILE_ROLE.MANIFEST);
});

test("a text file reads as it was given, byte for byte", async () => {
  const core = await surveyCore();
  const [site] = core.packageFiles();
  for (const f of site.files) {
    const r = core.readPackageFile(site.label, f.path);
    assert.equal(r.state, FILE_STATE.TEXT, f.path);
    assert.equal(r.text, text(surveyPackages()[site.label][f.path]), f.path);
    assert.equal(r.bytes, f.bytes);
  }
});

test("a preset's package is listed too, its example among them, which stays as the package has it when the text is edited", async () => {
  const core = desk();
  core.add({ packages: { lens: lensPackage() } });
  await core.openPreset("lens", "examples/bench.js");
  const original = text(lensPackage()["examples/bench.js"]);
  assert.deepEqual(core.packageFiles().map((p) => p.name), ["lens"]);
  const done = await core.apply(`${core.text}\n// edited\n`);
  assert.equal(done.ok, true);
  assert.equal(core.readPackageFile("lens", "examples/bench.js").text, original);
  assert.ok(core.packageFiles()[0].files.some((f) => f.path === "examples/bench.js" && f.role === FILE_ROLE.EXAMPLE), "still listed after a text built again");
});

/** A package in memory, whose manifest lists `listed`; it need not load. */
const planted = (files, listed = Object.keys(files)) => ({ "wb-package.json": bytes(JSON.stringify({ name: "planted", entry: {}, files: Object.fromEntries(listed.map((p) => [p, "x"])) })), ...files });

test("a binary file and a very large one are said to be so, and not decoded; one at the limit is shown", async () => {
  const loaded = await loadPackagesOnly({ p: planted({
    "image.bin": new Uint8Array([0xff, 0xfe, 0x00, 0x80]),
    "nul.txt": bytes("a\0b"),
    "big.csv": bytes("x".repeat(MAX_SHOWN_BYTES + 1)),
    "limit.csv": bytes("x".repeat(MAX_SHOWN_BYTES)),
    "text.csv": "given as a string",
  }) }, env);
  const state = (path) => readPackageFile(loaded, "p", path);
  assert.deepEqual([state("image.bin").state, state("image.bin").bytes, state("image.bin").text], [FILE_STATE.BINARY, 4, undefined]);
  assert.equal(state("nul.txt").state, FILE_STATE.BINARY);
  assert.deepEqual([state("big.csv").state, state("big.csv").text], [FILE_STATE.LARGE, undefined]);
  assert.equal(state("limit.csv").state, FILE_STATE.TEXT);
  assert.equal(state("text.csv").text, "given as a string");
});

test("a package that did not load is listed all the same, so its fault can be read; a listed file it lacks is missing", async () => {
  const loaded = await loadPackagesOnly({ broken: planted({ "a.js": bytes("export const a = 1;\n") }, ["a.js", "gone.js"]) }, env);
  assert.equal(loaded.packages.length, 0);
  const [p] = packageFiles(loaded);
  assert.deepEqual([p.label, p.name], ["broken", "planted"]);
  assert.deepEqual(p.files.map((f) => f.path).sort(), ["a.js", "gone.js", "wb-package.json"]);
  assert.equal(readPackageFile(loaded, "broken", "a.js").text, "export const a = 1;\n");
  assert.equal(readPackageFile(loaded, "broken", "gone.js").state, FILE_STATE.MISSING);
});

test("only listed files are read; a manifest that is not JSON lists the files given, dotfiles left out", async () => {
  const loaded = await loadPackagesOnly({ p: planted({ "a.js": bytes("1"), "stray.js": bytes("2") }, ["a.js"]), bad: { "wb-package.json": bytes("{ nope"), "b.js": bytes("3"), ".env": bytes("secret") } }, env);
  const [p, bad] = packageFiles(loaded);
  assert.deepEqual(p.files.map((f) => f.path).sort(), ["a.js", "wb-package.json"]);
  assert.equal(readPackageFile(loaded, "p", "stray.js").state, FILE_STATE.MISSING);
  assert.deepEqual([bad.name, bad.files.map((f) => f.path).sort()], ["bad", ["b.js", "wb-package.json"]]);
  assert.equal(readPackageFile(loaded, "bad", ".env").state, FILE_STATE.MISSING);
  assert.equal(readPackageFile(loaded, "nowhere", "a.js").state, FILE_STATE.MISSING);
});

test("a manifest that is not JSON: the manifest and every file a package could hold can be opened, nothing else, all read only with what to do", async () => {
  const core = desk();
  core.add({ packages: { bad: { "wb-package.json": bytes("{ nope"), "b.js": bytes("3"), "lib/c.js": bytes("4"), "a//d.js": bytes("5"), "../e.js": bytes("6"), "f?.js": bytes("7") } }, glue: { path: "workbench.js", text: "export default () => 0;\n" } });
  await core.open();
  const [bad] = core.packageFiles();
  assert.deepEqual(bad.files.map((f) => f.path), ["b.js", "lib/c.js", "wb-package.json"]);
  assert.equal(core.readPackageFile("bad", "wb-package.json").text, "{ nope");
  assert.match(core.readPackageFile("bad", "b.js").locked, /download the package.*manifest.*upload it again/);
  assert.equal(core.readPackageFile("bad", "../e.js").state, FILE_STATE.MISSING);
});

test("a module the manifest lists in files alone is listed as a library, which it is; any other such file as other", async () => {
  const loaded = await loadPackagesOnly({ p: planted({ "a.js": bytes("1"), "data.csv": bytes("2") }, ["a.js", "data.csv"]) }, env);
  const role = Object.fromEntries(packageFiles(loaded)[0].files.map((f) => [f.path, f.role]));
  assert.deepEqual([role["a.js"], role["data.csv"]], [FILE_ROLE.LIBRARY, FILE_ROLE.OTHER]);
});

test("a Core with nothing opened lists nothing", () => {
  assert.deepEqual(desk().packageFiles(), []);
  assert.equal(desk().readPackageFile("p", "a.js").state, FILE_STATE.MISSING);
});

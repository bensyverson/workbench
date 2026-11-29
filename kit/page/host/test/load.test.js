// The host's loader on the real kit: the survey (examples/survey: three packages whose views are one stack) and the
// seams trial's bounce and swarm load, compose, and run, from folders read the way the page reads a fetch; and each
// refusal reaches a diagnostic. None is a founding example. Modules are imported from data: URLs here (the page uses
// blob: URLs).

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { createRun } from "../../../run/index.js";
import { loadWorkbench, loadPreset } from "../load.js";
import { env as fixtureEnv, survey, surveyGlue, surveyPackages, preset } from "./examples-fixture.js";

/** @type {import("../load.js").LoadEnv} */
const env = fixtureEnv;
const root = (/** @type {string} */ p) => fileURLToPath(new URL(`../../../../${p}`, import.meta.url));

const SEAMS = "scripts/seams-trial/fixtures/valid-3";

/** The seams trial's fixture: its two packages and its glue. */
async function wallGnats() {
  const packages = Object.fromEntries(["bounce", "swarm"].map((n) => [n, readPackageDir(root(`${SEAMS}/${n}`))]));
  return loadWorkbench({ packages, glue: { path: "workbench.js", text: readFileSync(root(`${SEAMS}/compose/workbench.js`), "utf8") } }, env);
}
/** The survey with its glue's text changed. @param {(text: string) => string} change */
async function surveyWith(change) {
  const text = change(surveyGlue());
  assert.notEqual(text, surveyGlue(), "the change found its place in the glue");
  return loadWorkbench({ packages: surveyPackages(), glue: { path: "workbench.js", text } }, env);
}

test("the survey loads, builds and runs", async () => {
  const w = await survey();
  assert.equal(w.composed.name, "survey");
  assert.match(w.plan.join("\n"), /ground\.out\.taken → log\.in\.mark/);
  const run = createRun(w.composed, { runtimes: w.runtimes });
  run.runUntil(1);
  assert.deepEqual(run.diagnostics.filter((d) => d.severity === "error"), []);
  assert.ok(w.packages.every((p) => p.loaded.runtime));
  assert.equal(w.sourceName, "workbench.js");
});

test("a glue that wires a page Control to a part gives the composed page that Control; one that does not is told so (S120), and still loads", async () => {
  const w = await survey();
  assert.deepEqual(w.diagnostics.filter((d) => d.code === "S120"), []);
  const page = /** @type {any} */ (w.composed.parts.find((/** @type {any} */ p) => p.dialect === "page"));
  assert.ok(page?.controls?.drive, "the composed page lists the rover's drive Control");
  const unwired = await surveyWith((t) => t.replace("    .wire(page.out.drive, scout.in.drive)\n", ""));
  assert.deepEqual(unwired.diagnostics.map((d) => [d.code, d.severity]), [["S120", "warning"]]);
  assert.ok(unwired.composed, "a warning: the workbench runs, and nobody can drive it");
});

test("the seams trial's bounce and swarm load and run", async () => {
  const w = await wallGnats();
  assert.deepEqual(w.diagnostics.filter((d) => d.severity === "error"), []);
  const run = createRun(w.composed, { runtimes: w.runtimes });
  run.runUntil(2);
  assert.deepEqual(run.diagnostics.filter((d) => d.severity === "error"), []);
});

test("a glue's rebuild builds one part again with an argument overridden (callGlue's args), a Grip's or a Control's preview (leaf UYk5XG)", async () => {
  const w = await wallGnats();
  const rebuild = w.rebuild;
  assert.ok(rebuild);
  const again = rebuild("table", {}, { args: { "table.ball#0:1.x": 50 } });
  assert.deepEqual([again.balls.cue.x, again.balls.eight.x], [50, 120], "the one call overridden");
  assert.equal(rebuild("table", {}).balls.cue.x, 40, "no override: the glue's own record");
  assert.throws(() => rebuild("table", {}, { args: { "table.ball#0:1.x": "far" } }), /did not build|B0/, "a value the Grammar refuses");
});

test("a package that does not load gives its K diagnostics, and nothing after it runs", async () => {
  const files = surveyPackages(["site"]).site;
  files["site.dialect.js"] = `${files["site.dialect.js"]}\n// edited`;
  const w = await loadWorkbench({ packages: { site: files }, glue: { path: "workbench.js", text: "export default () => 1;" } }, env);
  assert.deepEqual(w.diagnostics.map((d) => d.code), ["K006"]);
  assert.equal(w.composed, null);
});

test("a package that imports a Node built-in is refused before any of it runs", async () => {
  const files = surveyPackages(["site"]).site;
  files["site.runtime.js"] = `import fs from "node:fs";\n${files["site.runtime.js"]}`;
  const w = await loadWorkbench({ packages: { site: files }, glue: { path: "workbench.js", text: "export default () => 1;" } }, env);
  assert.ok(w.diagnostics.length > 0 && w.diagnostics.every((d) => d.code === "K007"), JSON.stringify(w.diagnostics.map((d) => d.code)));
});

test("a glue that imports something else is S-free K007 and one that is not a composition says so", async () => {
  const packages = surveyPackages(["site"]);
  const bad = await loadWorkbench({ packages, glue: { path: "g.js", text: 'import fs from "node:fs";\nexport default () => 1;' } }, env);
  assert.equal(bad.diagnostics[0]?.code, "K007");
  // kit/compose's callGlue says so now (S103), not a host LOAD entry (review M4.4)
  const notOne = await loadWorkbench({ packages, glue: { path: "g.js", text: "export default () => 1;" } }, env);
  assert.equal(notOne.diagnostics[0]?.code, "S103");
  assert.match(notOne.diagnostics[0]?.message ?? "", /not a composition/);
});

test("a glue whose build-time code reads $ is S104 at its line, not a part built with undefined (review M2)", async () => {
  const w = await surveyWith((t) => t.replace("export default () => {", "export default ($) => {").replace(".field({ width: WIDTH, height: HEIGHT })", ".field({ width: $.wide, height: HEIGHT })"));
  assert.deepEqual(w.diagnostics.map((d) => [d.source, d.code]), [["glue", "S104"]]);
  assert.match(w.diagnostics[0].message, /\$\.wide/);
  assert.equal(w.composed, null);
});

test("a glue whose wire does not fit gives the S diagnostic with the glue's line", async () => {
  const w = await surveyWith((t) => t.replace('.wire(ground.out.taken, log.in.mark, { rename: { worth: "points" } })', ".wire(ground.out.taken, log.in.mark)"));
  const s = w.diagnostics.find((d) => d.code.startsWith("S") && d.severity === "error");
  assert.ok(s, JSON.stringify(w.diagnostics.map((d) => d.code)));
  assert.ok(typeof s.line === "number" && s.line > 0);
  assert.equal(w.composed, null);
});

test("a view's module is found relative to the UI module, as kit/package names it (review M4.5)", async () => {
  const { elementModuleUrl } = await import("../load.js");
  const files = { "wb-package.json": JSON.stringify({ name: "p", version: "1.0.0", kit: "0.4", entry: { dialect: "d.js", grammar: "g.js", ui: "ui/p.ui.js" }, files: Object.fromEntries(["d.js", "g.js", "ui/p.ui.js"].map((f) => [f, "sha256-" + "A".repeat(43) + "="])) }) };
  const pkg = /** @type {any} */ ({ files, urls: new Map([["ui/stage.js", "blob:stage"], ["stage.js", "blob:wrong"]]) });
  assert.deepEqual(elementModuleUrl(pkg, "./stage.js"), { url: "blob:stage", diagnostics: [] });
  assert.deepEqual(elementModuleUrl(pkg, "../../out.js"), { url: null, diagnostics: [] });
  const broken = elementModuleUrl(/** @type {any} */ ({ files: { "wb-package.json": "{" }, urls: new Map() }), "./stage.js");
  assert.equal(broken.url, null);
  assert.deepEqual(broken.diagnostics.map((d) => d.code), ["K001"], "a bad manifest is reported, not swallowed");
  const w = await preset("rover", "examples/scout.js");
  const p = w.packages[0];
  assert.equal(p.loaded.ui.views.rover.render, "./rover-mark.js", "a render view names its render file as its UI wrote it");
  assert.equal(elementModuleUrl(p, p.loaded.ui.views.rover.render).url, p.urls.get("rover-mark.js"));
});

test("a package's example loads as a one-part preset", async () => {
  const packages = surveyPackages(["rover"]);
  const w = await loadPreset({ packages, package: "rover", example: "examples/scout.js" }, env);
  assert.deepEqual(w.diagnostics.filter((d) => d.severity === "error"), []);
  const run = createRun(w.composed, { runtimes: w.runtimes });
  run.runUntil(1);
  assert.ok(run.state("scout"));
  assert.equal(typeof w.rebuild, "function", "kit/page's examplePreset gives the rebuild a build-time param edit needs");
  const missing = await loadPreset({ packages, package: "rover", example: "examples/99.js" }, env);
  assert.equal(missing.diagnostics[0]?.code, "LOAD");
});

test("reloadText builds a new text of the loaded Program on the packages already loaded: a glue, and a preset's example", async () => {
  const w = await wallGnats();
  const { reloadText } = await import("../load.js");
  assert.equal(w.program?.kind, "glue");
  const edited = w.source.replace(/x: 40\b/, "x: 44");
  assert.notEqual(edited, w.source, "the glue holds the literal");
  const again = await reloadText(w, edited, env);
  assert.deepEqual(again.diagnostics.filter((d) => d.severity === "error"), []);
  assert.equal(again.composed.parts.find((/** @type {any} */ p) => p.name === "table").record.balls.cue.x, 44);
  assert.equal(again.source, edited);
  assert.equal(again.packages, w.packages, "the packages are not loaded again");
  assert.equal(/** @type {any} */ (again.rebuild)("table", {}).balls.cue.x, 44, "its rebuild builds the new text");
  const broken = await reloadText(w, edited.replace("export default", "export defaul"), env);
  assert.equal(broken.composed, null);
  assert.ok(broken.diagnostics.some((d) => d.severity === "error"));

  const p = await preset("rover", "examples/scout.js");
  assert.deepEqual(p.program, { kind: "preset", package: "rover", example: "examples/scout.js", wirePage: true });
  const q = await reloadText(p, `${p.source}\n// edited\n`, env);
  assert.deepEqual(q.diagnostics.filter((d) => d.severity === "error"), []);
  assert.equal(q.source, `${p.source}\n// edited\n`);
  assert.ok(q.composed);
});

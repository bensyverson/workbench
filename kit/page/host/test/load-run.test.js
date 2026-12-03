// @ts-nocheck: loaded workbenches are generated, which TypeScript cannot follow here.
// The one way the host loads a Program: a workbench file and a package's example are both built by kit/define's
// `run`, and what the page runs is kit/workbench's composed record (the example's wrapped by `presetOf`). Diagnostics
// are at the author's lines, a warning stops nothing, a workbench file imports only kit/workbench and its packages,
// and a package with no runtime loads (issue BRMjlB). On the survey (examples/survey), which is not a game.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun } from "../../../run/index.js";
import { loadWorkbench, loadPreset, reloadText, runnable } from "../../../core/load.js";
import { hashText, textOf, MANIFEST_PATH } from "../../../package/index.js";
import { env, errors, mount, preset, surveyGlue, surveyPackages } from "./examples-fixture.js";

const lineOf = (text, part) => {
  const n = text.split("\n").findIndex((l) => l.includes(part));
  assert.ok(n >= 0, `${part} is in the text`);
  return n + 1;
};
const edit = (text, from, to) => {
  assert.ok(text.includes(from), `${from} is in the text`);
  return text.replace(from, to);
};
const found = (w) => w.diagnostics.map((d) => [d.code, d.severity, d.line]);
const load = (text, packages = surveyPackages()) => loadWorkbench({ packages, glue: { path: "workbench.js", text } }, env);

test("a workbench file and a preset give a composed record, a plan and a rebuild, and both run", async () => {
  const file = await load(surveyGlue());
  const alone = await preset("rover", "examples/scout.js");
  for (const [w, parts] of [[file, ["page", "ground", "scout", "log"]], [alone, ["page", "scout"]]]) {
    assert.deepEqual(errors(w), []);
    assert.deepEqual(w.composed.parts.map((p) => p.name), parts);
    assert.ok(w.plan.some((line) => line.startsWith("page.out.scout.drive → scout.in.drive")), w.plan.join("\n"));
    assert.equal(w.rebuild("scout", {}).name, "scout");
    assert.ok(runnable(w));
    const run = createRun(w.composed, { runtimes: w.runtimes, build: w.rebuild });
    run.runUntil(0.5);
    assert.deepEqual(run.diagnostics.filter((d) => d.severity === "error"), []);
  }
});

test("a part's diagnostic is at its own line, in a workbench file and in a preset", async () => {
  const bad = edit(surveyGlue(), ".sample({ at: [40, 50], worth: 2 })", '.sample({ at: [40, 50], worth: "two" })');
  const file = await load(bad);
  assert.equal(file.composed, null);
  assert.deepEqual(found(file).filter(([, s]) => s === "error"), [["B004", "error", lineOf(bad, 'worth: "two"')]]);
  assert.match(file.diagnostics[0].text, new RegExp(`^workbench\\.js:${lineOf(bad, 'worth: "two"')}: B004 `));
  assert.match(file.diagnostics[0].text, /\n {2}fix: /);

  const alone = await preset("rover", "examples/scout.js");
  const text = edit(alone.source, "max: 80", 'max: "far"');
  const again = await reloadText(alone, text, env);
  assert.equal(again.composed, null);
  assert.deepEqual(found(again).filter(([, s]) => s === "error"), [["B004", "error", lineOf(text, 'max: "far"')]]);
  assert.match(again.diagnostics[0].text, new RegExp(`^examples/scout\\.js:${lineOf(text, 'max: "far"')}: B004 `));
});

test("a warning is listed at its line and the workbench still builds, in a workbench file and in a preset", async () => {
  const text = edit(edit(surveyGlue(), "import { workbench }", "import { workbench, page }"), "    .part(log)\n", "    .part(log)\n    .wire(page.out.drive, scout.in.drive)\n");
  const w = await load(text);
  assert.deepEqual(found(w), [["S130", "warning", lineOf(text, ".wire(page.out.drive")]]);
  assert.ok(w.composed);
});

test("a wire that does not fit says both its sides, at the .wire call", async () => {
  const text = edit(surveyGlue(), '.wire(ground.out.taken, log.in.mark, { rename: { worth: "points" } })', ".wire(ground.out.taken, log.in.mark)");
  const w = await load(text);
  const s = w.diagnostics.find((d) => d.severity === "error");
  assert.equal(s.line, lineOf(text, ".wire(ground.out.taken, log.in.mark)"));
  assert.match(s.text, /\n {2}from: ground\.out\.taken/);
  assert.match(s.text, /\n {2}to: {3}log\.in\.mark/);
});

test("a workbench file imports kit/workbench and its packages by name, and nothing else", async () => {
  const w = await load(`import { tabs } from "kit/define";\n${surveyGlue()}`);
  assert.deepEqual(w.diagnostics.map((d) => [d.source, d.code, d.line]), [["file", "K007", 1]]);
  assert.match(w.diagnostics[0].message, /a workbench file imports only "kit\/workbench"/);
  assert.equal(w.composed, null);
});

test("a handle tested as a condition is S301 at its line, before the file runs", async () => {
  const text = edit(surveyGlue(), "  return workbench(", "  if (scout.out.at) log.title(\"x\");\n  return workbench(");
  const w = await load(text);
  assert.deepEqual(w.diagnostics.map((d) => [d.source, d.code, d.line]), [["file", "S301", lineOf(text, "if (scout.out.at)")]]);
  assert.equal(w.composed, null);
});

test("a file that returns a Program that is no workbench, or exports no function, is H005", async () => {
  const one = await load('import { rover } from "rover";\nexport default () => rover("scout").field({ width: 160, height: 100 }).start({ at: [1, 1] }).param("speed", { value: 30, min: 5, max: 80 });\n', surveyPackages(["rover"]));
  assert.deepEqual(one.diagnostics.map((d) => d.code), ["H005"]);
  assert.match(one.diagnostics[0].message, /not a workbench/);
  assert.equal(one.composed, null);
  const none = await load("export const x = 1;\n", surveyPackages(["rover"]));
  assert.deepEqual(none.diagnostics.map((d) => d.code), ["H005"]);
  assert.match(none.diagnostics[0].message, /default export is missing/);
});

test("a file that throws as it runs is H005 at the line that threw", async () => {
  const text = edit(surveyGlue(), ".part(scout)", ".part(scoot)");
  const w = await load(text);
  assert.deepEqual(found(w), [["H005", "error", lineOf(text, ".part(scoot)")]]);
});

/** A survey package without its runtime. */
async function still(name) {
  const files = surveyPackages([name])[name];
  const manifest = JSON.parse(textOf(files[MANIFEST_PATH]));
  const runtime = manifest.entry.runtime;
  delete manifest.entry.runtime;
  delete manifest.files[runtime];
  delete manifest.tests;
  delete files[runtime];
  files[MANIFEST_PATH] = JSON.stringify(manifest);
  for (const path of Object.keys(manifest.files)) manifest.files[path] = await hashText(textOf(files[path]));
  files[MANIFEST_PATH] = JSON.stringify(manifest);
  return files;
}

test("BRMjlB: a workbench that imports a package with no runtime and makes no part of it loads and runs", async () => {
  const packages = { ...surveyPackages(), spare: await still("tally") };
  const manifest = JSON.parse(textOf(packages.spare[MANIFEST_PATH]));
  assert.equal(manifest.entry.runtime, undefined);
  // the spare is a second copy under another label: only its label is imported by the host, not by the file
  const w = await load(surveyGlue(), { site: packages.site, rover: packages.rover, tally: packages.tally, diagnostics: packages.diagnostics });
  assert.ok(runnable(w));
  const one = await load('import { workbench } from "kit/workbench";\nimport { rover } from "rover";\nimport { tally } from "tally";\n\nexport default () => {\n  const scout = rover("scout").field({ width: 160, height: 100 }).start({ at: [1, 1] }).param("speed", { value: 30, min: 5, max: 80 });\n  return workbench("alone").part(scout).show(scout);\n};\n', { rover: surveyPackages(["rover"]).rover, tally: await still("tally") });
  assert.deepEqual(one.diagnostics.filter((d) => d.code !== "S120"), []);
  assert.ok(runnable(one));
});

test("BRMjlB: a part whose package has no runtime builds, with a warning, and is not run", async () => {
  const w = await load(surveyGlue(), { ...surveyPackages(["site", "rover", "diagnostics"]), tally: await still("tally") });
  assert.deepEqual(errors(w), []);
  assert.deepEqual(w.diagnostics.map((d) => [d.code, d.severity]), [["LOAD", "warning"]]);
  assert.match(w.diagnostics[0].message, /tally has no runtime/);
  assert.deepEqual(w.composed.parts.map((p) => p.name), ["page", "ground", "scout", "log"]);
  assert.equal(runnable(w), false);
});

test("a preset of a package with no runtime is built the same way: a warning, not run", async () => {
  const w = await loadPreset({ packages: { tally: await still("tally") }, package: "tally", example: "examples/log.js" }, env);
  assert.deepEqual(w.diagnostics.map((d) => [d.code, d.severity]), [["LOAD", "warning"]]);
  assert.ok(w.composed);
  assert.equal(runnable(w), false);
});

/** A package whose instances hold child instances, so two parts can each have a call at one address. */
async function rackPackage() {
  const files = {
    "rack.dialect.js": `import { defineDialect, exact } from "kit/define";
export const rackDialect = defineDialect({ name: "rack", numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, frames: {},
  state: { n: "f64" }, text: (s) => "rack " + s.n, ports: { in: {}, out: {} } });
`,
    "rack.grammar.js": `import { defineGrammar, name, data } from "kit/define";
import { rackDialect } from "./rack.dialect.js";
export const rack = defineGrammar(rackDialect, { root: "rack", constructs: {
  rack: { opens: [name()] },
  row: { parent: "rack", opens: [name()], slots: { at: { kind: "decl", args: [data("number", { min: 0, max: 9 })], once: true } } },
} });
`,
    "rack.runtime.js": `import { defineRuntime } from "kit/define";
import { rack } from "./rack.grammar.js";
export const rackRuntime = defineRuntime(rack, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), step: (s) => s });
`,
  };
  const hashes = {};
  for (const [path, text] of Object.entries(files)) hashes[path] = await hashText(text);
  const manifest = { name: "rack", version: "0.1.0", kit: "0.5", description: "A rack of rows.", entry: { dialect: "rack.dialect.js", grammar: "rack.grammar.js", runtime: "rack.runtime.js" }, files: hashes };
  return { ...files, [MANIFEST_PATH]: JSON.stringify(manifest) };
}

test("an argument preview reaches the part's own call when another part has a call at the same address", async () => {
  const text = `import { workbench } from "kit/workbench";
import { rack } from "rack";
export default () => {
  const a = rack("a").row("x").at(1);
  const b = rack("b").row("x").at(2);
  return workbench("two").part(a).part(b).show(a);
};
`;
  const w = await load(text, { rack: await rackPackage() });
  assert.deepEqual(errors(w), []);
  for (const [part, at] of [["a", 1], ["b", 2]]) {
    assert.equal(w.rebuild(part, {}, { args: { "x.at:0": 5 } }).row[0].at, 5);
    assert.equal(w.rebuild(part, {}, { args: { [`${part}/x.at:0`]: 5 } }).row[0].at, 5);
    assert.equal(w.rebuild(part, {}).row[0].at, at);
  }
  assert.throws(() => w.rebuild("a", {}, { args: { "y.at:0": 5 } }), /no call of the Program is at 'y\.at:0'/);
  assert.throws(() => w.rebuild("a", {}, { args: { "x.at:0": 12 } }), /did not build/);
  const { s, commits } = mount(w);
  assert.deepEqual(s.viewEvent("a", "wb-edit", { to: "arg.x.at:0", value: 5 }), []);
  assert.equal(s.recordOf("a").row[0].at, 5);
  assert.equal(s.recordOf("b").row[0].at, 2);
  assert.deepEqual(commits, [{ part: "a", to: "arg.x.at:0", value: 5 }]);
});

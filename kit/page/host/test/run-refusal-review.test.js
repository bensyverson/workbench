// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// Probes from the independent review of f196518, on the host's side: what the session does with a param event the run
// judges (kit/run's run.refusal and N017), what session.install takes in place, and the render check of a text built
// again. Each test is a finding's reproduction or a check that held; a skipped one is a finding filed and not fixed,
// and its skip reason names it. The run's own probes are kit/run/test/param-build-review.test.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset, reloadText, renderCheckThrew } from "../../../core/load.js";
import { diagnosticsAfter } from "../../../core/editor.js";
import { headless } from "../view-check.js";
import { createSession } from "../session.js";
import { plant, RENDER_FIXTURE } from "../fixtures/render-fixture.js";
import { hashText, MANIFEST_PATH } from "../../../package/index.js";
import { voicePackage, duoGlue } from "./voice-fixture.js";
import { stillPackages, stillGlue } from "./still-fixture.js";
import { fountainPackage } from "./fountain-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
};
const errors = (loaded) => loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);
const dir = (p) => fileURLToPath(new URL(`../../../../${RENDER_FIXTURE.dir}/${p}`, import.meta.url));
// the fountain is a package held in memory (test/fountain-fixture.js), not a trial's record (leaf daJRkn)
const PARTICLES = await fountainPackage();

/** A particle fountain whose `cap` is read at build time: declared -10..100000, and the Program builds only with a whole number from 1 to 10000. */
async function fountain() {
  const particles = await plant(PARTICLES, "examples/01.js", (t) => t.replace(`.param("wind", { value: 0, min: -100, max: 100 })`, `.param("wind", { value: 0, min: -100, max: 100 })\n  .param("cap", { value: 500, min: -10, max: 100000 })`).replace(".maxParticles(500)", ".maxParticles($.cap)"));
  const loaded = await loadPreset({ packages: { particles }, package: "particles", example: "examples/01.js" }, env);
  assert.deepEqual(errors(loaded), []);
  return loaded;
}
function started(loaded) {
  const h = headless();
  const commits = [], staged = [];
  const session = createSession(loaded, { requestFrame: h.requestFrame, onCommit: (c) => commits.push(c), onStage: (r) => staged.push(...r), onProblem: () => {} });
  session.page.unlock?.(); session.start(); h.frames(3);
  return { session, h, commits, staged, run: session.page.run };
}

// Finding 1, at the host (fixed in kit/run/scheduler.js): kit/page stamps a page input ahead of T, so one can stand in
// the log, not yet applied, when a view's wb-param arrives. With an input to the same part pending, the run put off
// judging a build-time value until it applied, noted N017 there, and returned from the call: session.setParam gave no
// refusal, and the event's commit handed the refused value to the editor's write.
test("review 1: with an input to the part pending, a view's wb-param the Program does not build with is refused, by the judge and by the event, and nothing is committed", async () => {
  const loaded = await fountain();
  const b = started(loaded);
  const part = loaded.composed.parts.find((p) => p.name !== "page").name;
  // paused and stepped (the page's Step button): the run stands at the instant it just ran
  b.session.pause(); b.session.step();
  assert.equal(b.run.hashes.at(-1).T, `${b.run.T.n}/${b.run.T.d}`, "T is the last instant run, so the next input the host puts in force is stamped a millisecond after it");
  // an input to the part stamped where the page stamps one while paused: the first millisecond after T
  b.run.input({ kind: "in", part, name: "burst", value: { at: [10, 10] }, T: (Math.floor(b.run.seconds * 1000) + 1) / 1000 });
  assert.equal(b.run.log.inputs.at(-1).kind, "in", "pending");
  const detail = { param: "cap", value: 0, phase: "commit" };
  assert.deepEqual(b.session.viewJudge(part, "wb-param", detail).map((d) => d.code), ["N017"], "the judge");
  assert.deepEqual(b.session.viewEvent(part, "wb-param", detail).map((d) => d.code), ["N017"], "the event");
  assert.equal(b.run.params(part).cap, 500);
  assert.deepEqual(b.commits, [], "a refused value is never handed to the editor's write");
  assert.deepEqual(b.run.diagnostics.filter((d) => d.code === "N017"), []);
  // what must still work: a value that builds
  assert.deepEqual(b.session.viewEvent(part, "wb-param", { param: "cap", value: 300, phase: "commit" }), []);
  assert.equal(b.run.params(part).cap, 300);
  b.session.stop();
});

// Finding 5 (fixed): load.js's withRenderCheck listed a check that threw as a whole as a LOAD error, and editor.js's
// diagnosticsAfter tells the render check's diagnostics by their W code. So when the check of a text put in force in
// place threw, the earlier text's W findings were dropped and the throw was not listed: the views read as checked and
// clean. And a load whose own check threw kept that error after a text whose check ran. The throw is listed as W010
// now (kit/view's code for a check that threw), which is the render check's and so is replaced with it.
test("review 5: a render check that threw on a text put in force in place is listed, and one that threw at load is replaced", () => {
  const threw = renderCheckThrew(new Error("boom"));
  assert.equal(threw.code, "W010", "the loader lists the throw under the render check's own code");
  assert.equal(threw.severity, "error");
  assert.match(threw.message, /the render check threw: boom/);
  const w009 = { source: "package pins", code: "W009", severity: "error", message: "board.view.panel: can send 40" };
  const kept = { source: "package pins", code: "K000", severity: "warning", message: "a package's own" };
  const load = { source: "composition", code: "LOAD", severity: "error", message: "the load's own" };
  assert.deepEqual(diagnosticsAfter({ diagnostics: [kept, w009] }, { diagnostics: [threw] }), [kept, threw], "the new text's check threw: said, not read as clean");
  assert.deepEqual(diagnosticsAfter({ diagnostics: [kept, threw] }, { diagnostics: [] }), [kept], "the load's check threw and the new text's ran clean");
  // what must still work: a load's other diagnostics stay, and a W finding replaces a W finding
  assert.deepEqual(diagnosticsAfter({ diagnostics: [kept, load, threw] }, { diagnostics: [w009] }), [kept, load, w009]);
});

/**
 * A synth voice as a preset whose example reads `voices` at build time (the spread it declares is five times it): the
 * Program refuses seven voices. `cutoff` is read at run time only.
 */
async function patch() {
  const files = await voicePackage();
  const example = `import { voice } from "../voice.grammar.js";
const spreadOf = (n, cutoff) => {
  if (n === 7) throw new Error("seven voices do not divide the spread");
  if (n === 3 && cutoff > 500) throw new Error("three voices need a cutoff of 500 or less");
  return n * 5;
};
export default ($) => voice("lead")
  .param("voices", { value: 2, min: 1, max: 16 })
  .param("cutoff", { value: 440, min: 20, max: 2000 })
  .param("spread", { value: spreadOf($.voices, $.cutoff), min: 0, max: 100 });
`;
  const manifest = JSON.parse(String(files[MANIFEST_PATH]));
  manifest.examples = ["examples/01.js"];
  manifest.files["examples/01.js"] = await hashText(example);
  const loaded = await loadPreset({ packages: { voice: { ...files, "examples/01.js": example, [MANIFEST_PATH]: `${JSON.stringify(manifest, null, 2)}\n` } }, package: "voice", example: "examples/01.js" }, env);
  assert.deepEqual(errors(loaded), []);
  return loaded;
}

// Finding 6 (fixed): the run judges a build-time edit when it is logged only when nothing of the part's waits in the
// log before it. Behind a param or a rebuild input of the same part it is logged, built as it applies, and noted
// (N017) when the part does not build with it: the call returns. session.setParam read only what the call threw, so
// it gave no refusal, and the event's commit handed the refused value to the editor's write.
test("review 6: with a param input of the part waiting in the log, a wb-param the Program does not build with is refused by the event, and nothing is committed", async () => {
  const loaded = await patch();
  const b = started(loaded);
  const part = "lead";
  b.session.pause();
  // paused and stepped, the run stands at the instant it just ran, and the host stamps its next input the first
  // millisecond after it: a param input of the part stamped there waits in the log before that one
  const waiting = (value) => {
    b.session.step();
    b.run.input({ kind: "param", part, name: "cutoff", value, T: (Math.floor(b.run.seconds * 1000) + 1) / 1000 });
    assert.deepEqual([b.run.log.inputs.at(-1).name, b.run.params(part).cutoff === value], ["cutoff", false], "waiting");
  };
  waiting(500);
  const detail = { param: "voices", value: 7, phase: "commit" };
  assert.deepEqual(b.session.viewEvent(part, "wb-param", detail).map((d) => d.code), ["N017"], "the event says what the run noted");
  assert.equal(b.run.params(part).voices, 2, "not applied");
  // a refused call moves nothing (2026-11-29, judging an edit: until then it applied what waited and noted its own)
  assert.equal(b.run.params(part).cutoff, 440, "the input before it still waits");
  assert.deepEqual(b.commits, [], "a refused value is never handed to the editor's write");
  assert.deepEqual(b.run.diagnostics.filter((d) => d.code === "N017"), [], "refused before it was logged: no note");
  // session.setParam, which the generated panel's param editor calls, answers the same way
  waiting(600);
  assert.deepEqual(b.session.setParam(part, "voices", 7).map((d) => d.code), ["N017"]);
  assert.equal(b.run.params(part).cutoff, 500, "the step before the second wait applied the first; the second waits");
  // what must still work: a value that builds, behind a waiting input and with nothing waiting, is taken and committed
  waiting(700);
  assert.deepEqual(b.session.viewEvent(part, "wb-param", { param: "voices", value: 4, phase: "commit" }), []);
  assert.deepEqual([b.run.params(part).voices, b.run.params(part).cutoff], [4, 700]);
  assert.deepEqual(b.commits, [{ part, to: "param.voices", value: 4 }]);
  // and with nothing waiting the run refuses before it logs, as before: the same code, and no note
  const notes = b.run.diagnostics.length;
  assert.deepEqual(b.session.viewEvent(part, "wb-param", detail).map((d) => d.code), ["N017"]);
  assert.equal(b.run.diagnostics.length, notes);
  b.session.stop();
});

// An edited text's declared value wins over the run's, and a run's value of an unchanged declaration is kept where the
// declaration takes it (issue 09sxTq). The Program may still refuse the two together: three voices need a cutoff of 500
// or less. The text builds with its own values, so the Apply must not throw: the run cannot take it as an edit.
const threeVoices = (t) => t.replace(`.param("voices", { value: 2,`, `.param("voices", { value: 3,`);

test("review: a preset's text put in force with another declared value takes it, and keeps the run's other values", async () => {
  const loaded = await patch();
  const b = started(loaded);
  assert.deepEqual(b.session.setParam("lead", "cutoff", 450), []);
  const next = await reloadText(loaded, threeVoices(loaded.source), env);
  assert.deepEqual(errors(next), []);
  assert.deepEqual(b.session.install(next), { ok: true });
  assert.deepEqual([b.run.params("lead").voices, b.run.params("lead").cutoff], [3, 450]);
  assert.deepEqual(b.staged, []);
  b.session.stop();
});

test("a text that does not build with the run's values and its own new ones is not taken as an edit, and nothing throws", async () => {
  const loaded = await patch();
  const b = started(loaded);
  assert.deepEqual(b.session.setParam("lead", "cutoff", 600), []);
  const logged = b.run.log.inputs.length;
  const next = await reloadText(loaded, threeVoices(loaded.source), env);
  assert.deepEqual(errors(next), [], "the text builds with its own declared values");
  const r = b.session.install(next);
  assert.deepEqual([r.ok, r.reload], [false, true]);
  assert.match(r.why, /three voices need a cutoff of 500 or less/);
  assert.equal(b.run.log.inputs.length, logged);
  assert.deepEqual([b.run.params("lead").voices, b.run.params("lead").cutoff], [2, 600]);
  b.session.stop();
});

test("a scrub back to values the text in force does not build with says so once, and does not throw", async () => {
  const loaded = await patch();
  const b = started(loaded);
  assert.deepEqual(b.session.setParam("lead", "cutoff", 600), []);
  b.h.frames(3);
  const then = b.run.seconds;
  b.h.frames(3);
  assert.deepEqual(b.session.setParam("lead", "cutoff", 450), []);
  b.h.frames(3);
  assert.deepEqual(b.session.install(await reloadText(loaded, threeVoices(loaded.source), env)), { ok: true });
  b.h.frames(3);
  b.session.scrub(then);
  b.session.scrub(then);
  assert.deepEqual([b.run.params("lead").voices, b.run.params("lead").cutoff], [2, 600], "what played stands");
  assert.deepEqual(b.staged.map((d) => d.code), ["H012"]);
  assert.match(b.staged[0].message, /three voices need a cutoff of 500 or less/);
  b.session.stop();
});

// Finding 7 (a surviving mutant: a wire's `convert` compared in shapeOf): a wire's conversions and a glue edge's
// numbers are the run's to plan again from the records in force (kit/run's replan.js), so a text whose composed record
// differs from the running one only there is put in force in place.
test("review 7: a text whose composed record differs only in a wire's planned conversions, or a glue edge's numbers, installs in place", async () => {
  const loaded = await loadWorkbench({ packages: Object.fromEntries(RENDER_FIXTURE.packages.map((n) => [n, readPackageDir(dir(n))])), glue: { path: "workbench.js", text: readFileSync(dir(RENDER_FIXTURE.glue), "utf8") } }, env);
  assert.deepEqual(errors(loaded), []);
  const b = started(loaded);
  const next = await reloadText(loaded, `// a note\n${loaded.source}`, env);
  assert.deepEqual(errors(next), []);
  assert.ok(next.composed.wires.length > 0 && next.composed.frames.length > 0);
  // what a record whose extent moved would give: other conversions on a wire, other numbers on the glue's edge
  const moved = { ...next, composed: { ...next.composed, wires: next.composed.wires.map((w) => ({ ...w, convert: [...w.convert, { kind: "moved" }] })), frames: next.composed.frames.map((f) => ({ ...f, edge: { moved: true } })) } };
  const T = b.run.seconds;
  assert.deepEqual(b.session.install(moved), { ok: true });
  assert.equal(b.run.seconds >= T, true, "the same run");
  // what must still be a new run: a wire that differs in anything else
  const rewired = { ...next, composed: { ...next.composed, wires: next.composed.wires.map((w, i) => (i === 0 ? { ...w, delay: !w.delay } : w)) } };
  const r = b.session.install(rewired);
  assert.equal(r.ok, false);
  assert.match(r.why, /its wires/);
  b.session.stop();
});

// Sound: a text that changes nothing the run reads is put in force in place, on a synth of two voices, a timeless
// lens and camera, the render fixture and a preset; so is an edit of a param's declaration alone.
test("review: a text that differs in a comment, or in a param's declaration, installs in place on every fixture: no new run", async () => {
  const cases = [
    ["the render fixture", await loadWorkbench({ packages: Object.fromEntries(RENDER_FIXTURE.packages.map((n) => [n, readPackageDir(dir(n))])), glue: { path: "workbench.js", text: readFileSync(dir(RENDER_FIXTURE.glue), "utf8") } }, env), [(t) => t.replace("value: 0, min: -40", "value: 5, min: -50")]],
    ["two voices of a synth", await loadWorkbench({ packages: { voice: await voicePackage() }, glue: { path: "workbench.js", text: duoGlue() } }, env), [(t) => t.replace("value: 440, min: 20, max: 2000", "value: 450, min: 10, max: 3000")]],
    ["a lens and a camera, clock none", await loadWorkbench({ packages: await stillPackages(), glue: { path: "workbench.js", text: stillGlue() } }, env), []],
    ["a particles preset", await fountain(), [(t) => t.replace("min: -10, max: 100000", "min: -20, max: 100000")]],
  ];
  for (const [name, loaded, edits] of cases) {
    assert.deepEqual(errors(loaded), [], name);
    for (const edit of [(t) => `// a note\n${t}`, (t) => `${t}\n// a note\n`, ...edits]) {
      const b = started(loaded);
      const text = edit(loaded.source);
      assert.notEqual(text, loaded.source, `${name}: the edit changed the text`);
      const next = await reloadText(loaded, text, env);
      assert.deepEqual(errors(next), [], `${name}: the edited text builds`);
      const T = b.run.seconds;
      assert.deepEqual(b.session.install(next), { ok: true }, `${name}: ${text.slice(0, 40)}`);
      assert.equal(b.run.seconds >= T, true);
      b.session.stop();
    }
  }
});

// Sound, and untested until now (a mutation that leaves a preset's text unchecked survived the suite; the committed
// tests reload a glue only): a preset's example built again is checked again too. The fountain gets a render view whose
// range input can send 1 to 8 to `cap`: clean while the example declares cap 1..400, and W009 once it declares 1..4.
test("review: a preset's text built again is checked again, as a glue's is", async () => {
  const files = { ...PARTICLES };
  const set = async (path, text) => { files[path] = text; const m = JSON.parse(String(files[MANIFEST_PATH])); m.files[path] = await hashText(text); if (path.endsWith("-panel.js") && !m.modules.includes(path)) m.modules.push(path); files[MANIFEST_PATH] = `${JSON.stringify(m, null, 2)}\n`; };
  const change = async (path, from, to) => { const was = String(files[path]); assert.ok(was.includes(from), `${path} has ${from}`); await set(path, was.replace(from, to)); };
  await change("examples/01.js", `.param("wind", { value: 0, min: -100, max: 100 })`, `.param("wind", { value: 0, min: -100, max: 100 })\n  .param("cap", { value: 4, min: 1, max: 400 })`);
  await change("examples/01.js", ".maxParticles(500)", ".maxParticles($.cap)");
  await change("particles.ui.js", "  tiles: {", `  views: { panel: { render: "./particles-panel.js", label: "Panel" } },\n  tiles: {`);
  await set("particles-panel.js", "export function render(snapshot) { return `<form><input type=\"range\" min=\"1\" max=\"8\" step=\"1\" wb-param=\"cap\" value=\"${snapshot.params.cap}\"/></form>`; }\n");
  const loaded = await loadPreset({ packages: { particles: files }, package: "particles", example: "examples/01.js" }, env);
  const w = (l) => l.diagnostics.filter((d) => /^W/.test(d.code)).map((d) => `${d.code} ${d.message}`);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`), [], "the preset loads clean, its view checked");
  const narrow = await reloadText(loaded, loaded.source.replace("min: 1, max: 400", "min: 1, max: 4"), env);
  assert.ok(narrow.composed, "the edited example builds");
  assert.equal(w(narrow).length, 1, w(narrow).join("\n"));
  assert.match(w(narrow)[0], /^W009 .*wb-param="cap".* can send 5, which the host refuses: N008/);
  // and the text that fits the view is clean again
  assert.deepEqual(w(await reloadText(narrow, loaded.source, env)), []);
});

// Untested until now (the review: the `installed` line of editor-panel.js): the panel's Apply, on a text the session
// puts in force in place, replaces the load's render-check findings with the new text's and tells the host to show
// them. Over a stand-in DOM, with a session and a reload that are stubs.
test("review: the editor panel's Apply, put in force in place, replaces the load's render-check findings with the new text's and tells the host", async () => {
  class FakeNode {
    constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; }
    setAttribute(k, v) { this.attrs[k] = v; }
    append(...c) { this.children.push(...c); }
    replaceChildren() { this.children = []; }
  }
  const had = { Node: globalThis.Node, document: globalThis.document };
  globalThis.Node = FakeNode;
  globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }) };
  try {
    const { createEditorPanel } = await import("../editor-panel.js");
    const all = (n) => [n, ...(n.children ?? []).flatMap(all)];
    const kept = { source: "package pins", code: "K000", severity: "warning", message: "a package's own" };
    const stale = { source: "package pins", code: "W009", severity: "error", message: "board.view.panel: can send 40" };
    const fresh = { source: "package pins", code: "W009", severity: "error", message: "board.view.panel: can send 12" };
    const box = new FakeNode("div");
    let checked = 0;
    const installs = [];
    const panel = createEditorPanel({ box: () => box, listed: () => {}, reload: async (_loaded, text) => ({ composed: {}, source: text, diagnostics: [fresh, renderCheckThrew(new Error("boom"))] }), mount: async () => { throw new Error("no new run"); }, checked: () => { checked++; } });
    const c = { loaded: { program: {}, source: "a = 1;\n", sourceName: "x.js", diagnostics: [kept, stale] }, session: { install: (next) => { installs.push(next.source); return { ok: true }; }, recordOf: () => ({}), textInForce: () => true }, elements: new Map(), editor: null };
    panel.build(c);
    const r = await c.editor.apply("a = 2;\n");
    assert.equal(r.ok, true);
    assert.deepEqual(installs, ["a = 2;\n"]);
    assert.deepEqual(c.loaded.diagnostics.map((d) => [d.code, d.message]), [["K000", "a package's own"], ["W009", "board.view.panel: can send 12"], ["W010", "no view could be checked: the render check threw: boom"]]);
    assert.equal(checked, 1, "the host is told to show them");
    assert.ok(all(box).some((n) => n.tag === "textarea"));
  } finally {
    globalThis.Node = had.Node;
    globalThis.document = had.document;
  }
});

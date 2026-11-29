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
import { loadWorkbench, loadPreset, reloadText } from "../load.js";
import { diagnosticsAfter } from "../editor.js";
import { headless } from "../view-check.js";
import { createSession } from "../session.js";
import { plant, RENDER_FIXTURE } from "../fixtures/render-fixture.js";
import { hashText, MANIFEST_PATH } from "../../../package/index.js";
import { voicePackage, duoGlue } from "./voice-fixture.js";
import { stillPackages, stillGlue } from "./still-fixture.js";
import { fountainPackage } from "./fountain-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), compose: kit("compose/index.js") },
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
  const commits = [];
  const session = createSession(loaded, { context: h.context, requestFrame: h.requestFrame, onCommit: (c) => commits.push(c), onStage: () => {}, onProblem: () => {} });
  session.page.unlock?.(); session.start(); h.frames(3);
  return { session, h, commits, run: session.page.run };
}

// Finding 1, at the host (fixed in kit/run/scheduler.js): kit/page stamps a page input ahead of T, so one can stand in
// the log, not yet applied, when a view's wb-param arrives. With an input to the same part pending, the run put off
// judging a build-time value until it applied, noted N017 there, and returned from the call: session.setParam gave no
// refusal, and the event's commit handed the refused value to the editor's write.
test("review 1: with an input to the part pending, a view's wb-param the Program does not build with is refused, by the judge and by the event, and nothing is committed", async () => {
  const loaded = await fountain();
  const b = started(loaded);
  const part = loaded.composed.parts.find((p) => p.name !== "page" && p.layer === undefined).name;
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

// Finding 5 (to file): load.js's withRenderCheck lists a check that threw as a whole as a LOAD error ("the render
// check threw"), and editor.js's diagnosticsAfter tells the render check's diagnostics by their W code. So when the
// check of a text put in force in place throws, the earlier text's W findings are dropped and the throw is not
// listed: the views read as checked and clean. And a load whose own check threw keeps that error after a text whose
// check ran. kit/page/host/README.md: "A check that throws is listed ..., never swallowed".
test("review 5: a render check that threw on a text put in force in place is listed, and one that threw at load is replaced", { skip: "finding 5 of the review of f196518, to file: diagnosticsAfter drops the LOAD error of a render check that threw, and keeps a stale one" }, () => {
  const threw = { source: "composition", code: "LOAD", severity: "error", message: "the render check threw: boom" };
  const w009 = { source: "package pins", code: "W009", severity: "error", message: "board.view.panel: can send 40" };
  const kept = { source: "package pins", code: "K000", severity: "warning", message: "a package's own" };
  assert.deepEqual(diagnosticsAfter({ diagnostics: [kept, w009] }, { diagnostics: [threw] }), [kept, threw], "the new text's check threw: said, not read as clean");
  assert.deepEqual(diagnosticsAfter({ diagnostics: [kept, threw] }, { diagnostics: [] }), [kept], "the load's check threw and the new text's ran clean");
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

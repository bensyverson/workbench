// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The review of the canvas cut (commit aaa2f8e, leaf E2Ro1W): probes of what the cut kept, on behaviors whose only
// tests went with the canvas tests, and of what it left unsaid. The first two hold kept behavior; the skipped one is a
// finding's red probe. On examples/lens (one package, no founding example) and a two-part layered composition built
// from kit/draw's fixture Dialect, which lasts until kit/compose stops building layers.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, reloadText } from "../load.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { plant } from "../fixtures/render-fixture.js";
import { defineRuntime } from "../../../define/index.js";
import { compose, layer } from "../../../compose/index.js";
import { screen } from "../../../draw/fixtures/draw-dialects.js";
import { env, lensPackage } from "./examples-fixture.js";

const play = (f, to, from = 0) => { for (let ms = from; ms <= to; ms += 16) f.tick(ms); };

// session-stage.test.js held this over the host's own handles ("a Grip whose argument is not a literal is drawn
// disabled with its H011") and went whole with the canvas; nothing else loads a text with a computed argument and asks
// the session about its Grip. Here it is as a view meets it: its snapshot, the page's list, and a wb-grip.
test("a Grip whose argument in the loaded text is not a literal is disabled in its view's snapshot, listed once as H011 with the expression, and its wb-grip is refused; the other lens's Grip still drags", async () => {
  const first = await loadPreset({ packages: { lens: lensPackage() }, package: "lens", example: "examples/bench.js" }, env);
  const loaded = await reloadText(first, first.source.replace(".lens({ radius: 12, at: [30, 40] })", ".lens({ radius: 6 * 2, at: [30, 40] })"), env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames();
  const commits = [];
  const s = createSession(loaded, { requestFrame: f.requestFrame, onCommit: (c) => commits.push(c) });
  s.start(); play(f, 64);
  const grips = s.viewSnapshot("bench", "bench").grips;
  assert.deepEqual(grips.map((g) => [g.id, g.index, g.disabled]), [["radius", 0, true], ["radius", 1, false], ["move", 0, false], ["move", 1, false]]);
  play(f, 160, 80);
  s.viewSnapshot("bench", "bench");
  const listed = s.page.status().page.filter((d) => d.code === "H011");
  assert.equal(listed.length, 1, "one diagnostic while it lasts, not one a frame");
  assert.match(listed[0].message, /6 \* 2/);
  assert.equal(listed[0].severity, "warning");
  const refused = s.viewEvent("bench", "wb-grip", { grip: "radius", index: 0, at: [45, 40], phase: "commit" }, "bench");
  assert.deepEqual(refused.map((d) => d.code), ["H011"]);
  assert.match(refused[0].message, /6 \* 2/);
  assert.deepEqual(commits, [], "a refused Grip commits nothing");
  // what must still work: the lens whose radius is a literal
  assert.deepEqual(s.viewEvent("bench", "wb-grip", { grip: "radius", index: 1, at: [88, 60], phase: "commit" }, "bench"), []);
  assert.deepEqual(commits, [{ part: "bench", to: "arg.bench.lens#1:0.radius", value: 23 }]);
  s.stop();
});

// The cut kept the layer filter in session.js (userParts, the snapshot), controls.js and grip-desk.js until
// kit/compose stops building layer entries; every test that ran a page or a session over a layer went with the canvas
// tests (kit/page's layer.test.js and pointer.test.js, the layered cases of page.test.js and session-stage.test.js).
test("a session over a composition that shows a layer plays frames, steps and scrubs, and lists each part but not the layer: a layer has no state, params, Controls or Grips", () => {
  const tick = { clock: () => ({ tick: 1 / 8 }), init: () => ({ t: 0 }), step: (st, ctx) => ({ t: st.t + ctx.dt }) };
  const g = screen();
  const runtime = defineRuntime(g, tick);
  const a = g("a").size({ width: 40, height: 32 });
  const b = g("b").size({ width: 40, height: 32 });
  const composed = compose("x").part(a).part(b).frame(b.frame.px, a.frame.px, { scale: 1, offset: 0 }).show(layer("l", a.out.view, b.out.view)).build({ runtimes: [runtime] });
  assert.equal(composed.show, "l");
  assert.ok(composed.parts.some((p) => p.name === "l" && p.layer !== undefined), "the fixture has a layer entry");
  const loaded = { composed, runtimes: [runtime], packages: [], source: "", sourceName: "", diagnostics: [], options: {}, program: null, rebuild: null };
  const f = frames();
  const seen = [], problems = [];
  const s = createSession(loaded, { requestFrame: f.requestFrame, onFrame: (snap) => seen.push(snap), onProblem: (m) => problems.push(m) });
  s.start(); play(f, 500);
  assert.ok(s.page.run.seconds > 0.3, `the run went on: ${s.page.run.seconds}`);
  assert.equal(s.page.status().halted, null);
  assert.deepEqual(problems, [], "no snapshot threw on the layer");
  assert.deepEqual(seen.at(-1).parts.map((p) => p.part), ["a", "b"]);
  assert.deepEqual(s.page.controls(), []);
  assert.deepEqual(s.page.grips(), []);
  assert.deepEqual(s.forms(), []);
  s.pause(); s.step(); s.scrub(0.25);
  assert.equal(s.page.run.seconds, 0.25);
  assert.equal(s.textInForce(), true, "a layer has no text to put in force");
  assert.deepEqual(problems, []);
  s.stop();
});

// session-stage.test.js held a custom element stage's wb-param and wb-edit through `session.element`, where no part is
// named and the shown one is meant; what is left tests them from a view (a part named) and a stage's wb-control only.
// A custom element stage is kept until its own leaf, so this path is too. On the lens bench, shown alone.
test("a custom element stage's wb-param and wb-edit are the shown part's: a preview is logged, a commit goes to onCommit, and each refusal has the kit's code", async () => {
  const loaded = await loadPreset({ packages: { lens: lensPackage() }, package: "lens", example: "examples/bench.js" }, env);
  const f = frames();
  const commits = [];
  const s = createSession(loaded, { requestFrame: f.requestFrame, onCommit: (c) => commits.push(c) });
  s.start(); play(f, 32);
  const logged = (kind) => s.page.run.log.inputs.filter((e) => e.kind === kind);
  assert.deepEqual(s.element("wb-param", { param: "focus", value: 7, phase: "preview" }), []);
  assert.deepEqual(logged("param").map((e) => [e.part, e.name, e.value]), [["bench", "focus", 7]], "a preview is a logged param input of the shown part");
  assert.deepEqual(commits, [], "a preview commits nothing");
  assert.deepEqual(s.element("wb-param", { param: "focus", value: 8, phase: "commit" }), []);
  assert.deepEqual(commits.at(-1), { part: "bench", to: "param.focus", value: 8 });
  assert.deepEqual(s.element("wb-param", { param: "blur", value: 1 }).map((d) => d.code), ["H011"], "a param the Program does not declare");
  assert.deepEqual(s.element("wb-param", { param: "focus", value: 99 }).map((d) => d.code), ["N008"], "a value outside the declaration is the run's refusal");
  const n = logged("rebuild").length;
  assert.deepEqual(s.element("wb-edit", { to: "arg.bench.lens#1:0.radius", value: 30, phase: "preview" }), []);
  play(f, 64, 48);
  assert.equal(logged("rebuild").length, n + 1, "the preview is one logged rebuild");
  assert.equal(logged("rebuild").at(-1).record.lens[1].radius, 30);
  assert.deepEqual(s.element("wb-edit", { to: "arg.bench.lens#1:0.radius", value: 31, phase: "commit" }), []);
  assert.deepEqual(commits.at(-1), { part: "bench", to: "arg.bench.lens#1:0.radius", value: 31 });
  assert.deepEqual(s.element("wb-edit", { to: "arg.bench.lens#7:0.radius", value: 3 }).map((d) => d.code), ["H011"], "no call is at that address");
  assert.deepEqual(s.element("wb-edit", { to: "lens.radius", value: 3 }).map((d) => d.code), ["H011"], "not a target");
  assert.deepEqual(s.element("wb-edit", { to: "arg.bench.lens#1:0.radius", value: 400, phase: "commit" }).map((d) => d.code), ["H012"], "a value the Grammar refuses does not build");
  s.stop();
});

// FINDING 1 (review of aaa2f8e, to file against kit/define's cut of the UI stage): kit/define still refuses a Grip
// with nothing to draw it by naming the deleted path (U018, ui/validate.js: "needs a Draw stage: the host draws a
// Grip over the stage's Draw output", fix `stage: { draw: "<output>" }`). The host draws no Grip since this cut, so
// the advice leads to a workbench that loads clean and whose Grips nothing draws and no event reaches (seen in WebKit
// on scripts/lens-trial/fixtures/leg/optic, a UI with a Draw stage and a Grip: its text, "No diagnostics.", no
// handle). Planted here on examples/lens by taking its view away. The refusal itself is right and is asserted first;
// what is red is what it tells the author to do.
test("a Grip no view draws is refused at load, and the refusal sends its author to a view, not to a Draw stage the host no longer draws", { skip: "review-cut finding 1 (commit aaa2f8e): U018's message and fix still name the Draw stage and the host's handles; to file" }, async () => {
  const files = await plant(lensPackage(), "lens.ui.js", (t) => t.replace(/  views: \{[\s\S]*?\n  \},\n/, "").replace(/  layout: [^\n]*\n/, ""));
  assert.doesNotMatch(String(files["lens.ui.js"]), /views:|layout:/, "the fault is planted");
  const loaded = await loadPreset({ packages: { lens: files }, package: "lens", example: "examples/bench.js" }, env);
  const said = loaded.diagnostics.map((d) => `${d.code} ${d.message} ${d.fix ?? ""}`).filter((m) => /U018/.test(m));
  assert.ok(said.length > 0 && said.every((m) => /radius|move/.test(m)), "what must still hold: a Grip nothing draws does not load quietly");
  assert.doesNotMatch(said.join("\n"), /the host draws a Grip|stage: \{ draw/, "the host draws no Grip, and a Draw stage shows none");
});


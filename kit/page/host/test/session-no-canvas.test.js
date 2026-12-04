// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The workbench page has no canvas of the kit's own (leaf E2Ro1W, the first cut of the view-is-the-web deletion): a
// session is made from a loaded workbench and a frame source, and nothing else. What must still work with no canvas
// context and no image decoder: frames, a key, a view's Grip previewed and committed, a scrub; a part with no view is
// shown by its text and the page says nothing of a canvas it lacks. On examples/survey (keys), examples/views (a
// Grip), examples/render and the kiln fixture (no view at all): none is a founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset } from "../../../core/load.js";
import { createSession } from "../session.js";
import { headless } from "../view-check.js";
import { parseQuery } from "../../../core/sources.js";
import { frames } from "../../fixtures/bench.js";
import { env, survey, play } from "./examples-fixture.js";
import { kilnPackage } from "./tiles-fixture.js";

const example = (p) => fileURLToPath(new URL(`../../../../examples/${p}`, import.meta.url));
/** A workbench of examples/<dir>: its packages and its glue, as the page loads them. */
const workbench = async (dir, names) => {
  const w = await loadWorkbench({ packages: Object.fromEntries(names.map((n) => [n, readPackageDir(example(`${dir}/${n}`))])), glue: { path: "workbench.js", text: readFileSync(example(`${dir}/workbench.js`), "utf8") } }, env);
  assert.deepEqual(w.diagnostics.filter((d) => d.severity === "error"), []);
  return w;
};
/** A session with a frame source and nothing else: no canvas context, no decoder. */
const bare = (w, more = {}) => {
  const f = frames();
  const commits = [], staged = [], problems = [];
  const s = createSession(w, { requestFrame: f.requestFrame, onCommit: (c) => commits.push(c), onStage: (ds) => staged.push(...ds), onProblem: (m) => problems.push(m), ...more });
  return { s, f, commits, staged, problems };
};

test("a session made with no canvas context plays frames", async () => {
  const { s, f, problems } = bare(await survey());
  s.page.unlock();
  s.start();
  play(f, 500);
  assert.ok(s.page.run.seconds > 0.3, `the run went on: ${s.page.run.seconds}`);
  assert.equal(s.page.status().halted, null, "no frame threw for the want of a canvas");
  assert.deepEqual(problems, []);
  s.stop();
});

test("a session made with no canvas context takes a key", async () => {
  const { s, f } = bare(await survey());
  s.start(); f.tick(0); f.tick(16);
  s.page.unlock();
  const x0 = s.viewSnapshot("scout", "rover").state.x;
  assert.equal(s.key({ type: "keydown", code: "ArrowRight" }), true, "the arrow is the drive Control's");
  play(f, 1000, 32);
  assert.ok(s.viewSnapshot("scout", "rover").state.x > x0 + 20, "the rover went east");
  assert.deepEqual(s.page.run.log.inputs.filter((e) => e.kind === "control").map((e) => e.name), ["scout.drive"]);
  s.stop();
});

test("a session made with no canvas context previews and commits a view's Grip", async () => {
  const { s, f, commits, staged } = bare(await workbench("views", ["dots", "badge"]));
  s.start(); f.tick(0); f.tick(16);
  const at0 = s.viewSnapshot("plot", "field").grips[0].at;
  assert.deepEqual(at0, [40, 50], "the Grip's point is in its part's own frame");
  assert.deepEqual(s.viewEvent("plot", "wb-grip", { grip: "move", index: 0, at: [40, 50], phase: "preview" }), []);
  assert.deepEqual(s.viewEvent("plot", "wb-grip", { grip: "move", index: 0, at: [45, 52], phase: "preview" }), []);
  f.tick(32);
  assert.deepEqual(s.viewSnapshot("plot", "field").grips[0].at, [45, 52], "the preview shows in the view's snapshot");
  assert.deepEqual(commits, [], "a preview commits nothing");
  assert.deepEqual(s.viewEvent("plot", "wb-grip", { grip: "move", index: 0, at: [50, 50], phase: "commit" }), []);
  assert.deepEqual(commits, [{ part: "plot", to: "arg.plot.dot#0:0.at", value: [50, 50] }]);
  assert.deepEqual(staged, []);
  s.stop();
});

test("a session made with no canvas context scrubs: a rewind, then forward to the furthest point", async () => {
  const { s, f } = bare(await survey());
  s.page.unlock();
  s.start();
  play(f, 1000);
  const top = s.page.run.seconds;
  s.scrub(0.25);
  assert.equal(s.page.run.seconds, 0.25);
  assert.equal(s.page.driver.paused, true);
  s.scrub(top + 5);
  assert.equal(s.page.run.seconds, top, "never past where the run has been");
  s.step();
  assert.ok(s.page.run.seconds > top);
  s.stop();
});

test("a part with no view is shown by its Dialect's text, and the page lists nothing for the canvas it does not have", async () => {
  const w = await loadPreset({ packages: { kiln: await kilnPackage() }, package: "kiln", example: "examples/firing.js" }, env);
  assert.deepEqual(w.diagnostics.filter((d) => d.severity === "error"), []);
  const { s, f } = bare(w);
  s.start();
  play(f, 300);
  assert.equal(s.layout, null, "the kiln declares no view");
  const part = w.composed.show;
  assert.equal(typeof s.partText(part), "string");
  assert.ok(s.partText(part).length > 0, "its text(state)");
  assert.deepEqual(s.page.status().page, [], "nothing to draw is no diagnostic: the page draws nothing");
  s.stop();
});

test("examples/render plays with no canvas context, and its render view is handed its snapshot", async () => {
  const { s, f, staged } = bare(await workbench("render", ["pins", "tag"]));
  s.page.unlock();
  s.start();
  play(f, 200);
  assert.ok(s.layout, "it shows a layout of views");
  assert.equal(s.page.status().halted, null);
  assert.deepEqual(staged, []);
  s.stop();
});

test("the page and the session hold nothing of a canvas: the page's members and its status are these, and no more", async () => {
  const { s } = bare(await survey());
  // no drawing, canvas size, image sources or their promise, no routing of the hand, no hit test, no zoom or pan
  assert.deepEqual(Object.keys(s.page).sort(), ["blur", "cancelDrags", "control", "controlProblem", "controlWrites", "controls", "diagnostics", "driver", "dropDrags", "focus", "gestureParam", "grab", "grips", "keepingLater", "key", "locked", "logRebuild", "onUnlock", "options", "releasing", "run", "setParam", "stampOf", "start", "status", "stop", "unlock", "why", "withdrawPreviews", "writeProblem"]);
  assert.deepEqual(Object.keys(s.page.status()).sort(), ["T", "clock", "diagnostics", "halted", "locked", "page", "paused", "seconds", "timeline"], "status says nothing of a shown list or a canvas size");
  assert.equal("context" in s.page.options, false);
  // the host draws no Grip and has no navigator: a Grip is the view's to draw, from its snapshot, and its drag is a wb-grip
  assert.deepEqual(Object.keys(s).filter((k) => /^(grips|grab|fit|view)$|View$/.test(k)), []);
  s.stop();
});

test("the headless frame source of the render check and the fuzzer carries no canvas context", () => {
  const h = headless();
  assert.equal("context" in h, false);
  assert.equal(typeof h.requestFrame, "function");
});

test("the URL has no key for a renderer's limits: the query's keys are workbench, packages and preset", () => {
  assert.deepEqual(Object.keys(parseQuery("?workbench=w.js&packages=a,b&preset=a/examples/1.js")).sort(), ["packages", "preset", "workbench"]);
});

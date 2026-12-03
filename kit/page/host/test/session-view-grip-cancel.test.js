// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// A view's held drag ends (issue Afg8h5, from reviewer-view-97's probe P3): `wb-grip`'s phase "cancel" drops the drag
// and its preview, and the host drops a held drag when the part's text or record changes other than by that drag, and
// on a scrub. After any of these a commit alone is a whole drag from the Grip's own point. On the views fixture
// (examples/views: dots and badge, neither a founding example).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, reloadText } from "../../../core/load.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { renderDiagnostics } from "../view-check.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../examples/views/${p}`, import.meta.url));
const PACKAGES = { dots: readPackageDir(dir("dots")), badge: readPackageDir(dir("badge")) };
const GLUE = { path: "workbench.js", text: readFileSync(dir("workbench.js"), "utf8") };

async function fixture() {
  const loaded = await loadWorkbench({ packages: PACKAGES, glue: GLUE }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames();
  const commits = [], staged = [];
  const session = createSession(loaded, { requestFrame: f.requestFrame, onCommit: (c) => commits.push(c), onStage: (ds) => staged.push(...ds) });
  session.start(); f.tick(0); f.tick(16);
  return { loaded, session, f, commits, staged, log: (kind) => session.page.run.log.inputs.filter((e) => e.kind === kind) };
}
const grip = (b, detail) => b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 0, ...detail });
const at0 = (b) => b.session.viewSnapshot("plot", "field").grips[0].at;
/** A drag that takes hold 2, 3 off the handle and shows one preview: the handle stands at [45, 52]. */
function abandoned(b) {
  assert.deepEqual(grip(b, { at: [42, 53], phase: "preview" }), []);
  assert.deepEqual(grip(b, { at: [47, 55], phase: "preview" }), []);
  b.f.tick(32);
  assert.deepEqual(at0(b), [45, 52]);
}

test("a drag that is not ended goes on: preview, preview, commit keeps its hold (what a cancel must not break)", async () => {
  const b = await fixture();
  abandoned(b);
  assert.deepEqual(grip(b, { at: [50, 50] }), []);
  assert.deepEqual(b.commits, [{ part: "plot", to: "arg.plot.dot#0:0.at", value: [48, 47] }], "the hold was 2, 3 off the handle");
});

test("wb-grip cancel drops the held drag and its preview: the record before the drag is in force, nothing is written back, and a commit alone is a whole drag again", async () => {
  const b = await fixture();
  const before = b.session.recordOf("plot");
  abandoned(b);
  assert.notEqual(b.session.recordOf("plot"), before, "the preview's record is in force");
  assert.deepEqual(grip(b, { phase: "cancel" }), [], "a cancel needs no point");
  assert.equal(b.session.recordOf("plot"), before, "the record the drag began on, itself");
  assert.equal(b.session.textInForce(), true);
  assert.deepEqual(b.commits, [], "a cancel writes nothing back");
  b.f.tick(48);
  assert.deepEqual(at0(b), [40, 50], "the handle is back");
  assert.equal(b.staged.length, 0);
  // the probe's line: a commit alone is a whole drag from the Grip's own point
  assert.deepEqual(grip(b, { at: [50, 50] }), []);
  assert.deepEqual(b.commits, [{ part: "plot", to: "arg.plot.dot#0:0.at", value: [50, 50] }]);
});

test("a cancel is in the log: a replay of the log reaches the state the session is in", async () => {
  const b = await fixture();
  abandoned(b);
  grip(b, { phase: "cancel" });
  b.f.tick(48); b.f.tick(100);
  const T = b.session.page.run.seconds;
  const state = JSON.stringify(b.session.page.run.state("plot"));
  const f2 = frames();
  const again = createSession(b.loaded, { requestFrame: f2.requestFrame, run: { inputs: b.session.page.run.log.inputs, seed: b.session.page.run.log.header.seed } });
  again.page.driver.pause(); again.page.run.runUntil(T);
  assert.equal(JSON.stringify(again.page.run.state("plot")), state);
  assert.deepEqual(JSON.parse(state).dots[0].x, 40);
});

test("a cancel with no drag held is taken and logs nothing; one before the drag's first frame leaves no preview in the log", async () => {
  const b = await fixture();
  const logged = b.session.page.run.log.inputs.length;
  assert.deepEqual(grip(b, { phase: "cancel" }), []);
  assert.deepEqual(grip(b, { phase: "cancel", at: [1, 2] }), [], "a point is allowed, and unused");
  assert.equal(b.session.page.run.log.inputs.length, logged);
  assert.deepEqual(grip(b, { at: [44, 54], phase: "preview" }), []);
  assert.deepEqual(grip(b, { phase: "cancel" }), []);
  b.f.tick(32);
  assert.deepEqual(b.log("rebuild"), [], "the waiting preview was dropped with the drag");
  assert.deepEqual(at0(b), [40, 50]);
  assert.deepEqual(b.commits, []);
});

test("a cancel is checked as any wb-grip is: a detail that is not one is N012, and a phase the contract lacks still is", async () => {
  const b = await fixture();
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: 5, phase: "cancel" }).map((d) => d.code), ["N012"]);
  assert.deepEqual(grip(b, { index: 1.5, phase: "cancel" }).map((d) => d.code), ["N012"]);
  assert.deepEqual(grip(b, { at: "here", phase: "cancel" }).map((d) => d.code), ["N012"], "a point that is given is a point");
  const start = grip(b, { at: [1, 1], phase: "start" });
  assert.deepEqual(start.map((d) => d.code), ["N012"]);
  assert.match(start[0].message, /"cancel"/, "the message lists the phases");
  assert.deepEqual(grip(b, { phase: "preview" }).map((d) => d.code), ["N012"], "a preview and a commit need the point");
  assert.deepEqual(grip(b, {}).map((d) => d.code), ["N012"]);
});

test("a cancel ends only its own Grip's drag", async () => {
  const b = await fixture();
  abandoned(b);
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 1, phase: "cancel" }), []);
  assert.deepEqual(grip(b, { at: [50, 50] }), []);
  assert.deepEqual(b.commits.at(-1).value, [48, 47], "dot 0's drag was still held");
});

test("a scrub drops a held drag: the next commit alone is a whole drag from the Grip's own point", async () => {
  const b = await fixture();
  abandoned(b);
  // changed with the timeline holding the Program (2026-12-02): the preview is stamped at 0.016, and a scrub to there
  // shows it, where the page used to put the text's record back; the scrub now cancels the drag first, through the log
  b.session.scrub(0.008);
  assert.deepEqual(at0(b), [40, 50], "the scrub went back before the preview");
  assert.deepEqual(grip(b, { at: [50, 50] }), []);
  assert.deepEqual(b.commits.at(-1), { part: "plot", to: "arg.plot.dot#0:0.at", value: [50, 50] });
});

test("a seek drops a held drag too", async () => {
  const b = await fixture();
  abandoned(b);
  b.session.seek(0.1);
  assert.deepEqual(grip(b, { at: [50, 50] }), []);
  assert.deepEqual(b.commits.at(-1).value, [50, 50]);
});

test("a new text put in force drops a held drag: the next gesture reads the new text's point, not the old drag's", async () => {
  const b = await fixture();
  abandoned(b);
  const next = await reloadText(b.loaded, GLUE.text.replace("at: [40, 50]", "at: [60, 20]"), env);
  assert.deepEqual(b.session.install(next), { ok: true });
  b.f.tick(48);
  assert.deepEqual(at0(b), [60, 20]);
  assert.deepEqual(grip(b, { at: [70, 30] }), []);
  assert.deepEqual(b.commits.at(-1), { part: "plot", to: "arg.plot.dot#0:0.at", value: [70, 30] });
  // and a cancel the view sends late, for the drag the host already dropped, changes nothing
  const logged = b.session.page.run.log.inputs.length;
  assert.deepEqual(grip(b, { phase: "cancel" }), []);
  assert.equal(b.session.page.run.log.inputs.length, logged);
});

test("a record put in force by another event (a wb-edit of the part) drops a held drag", async () => {
  const b = await fixture();
  abandoned(b);
  assert.deepEqual(b.session.viewEvent("plot", "wb-edit", { to: "arg.plot.dot#1:0.r", value: 12 }), []);
  b.f.tick(48);
  assert.deepEqual(at0(b), [40, 50], "the edit's record was built from the text, without the drag's preview");
  assert.deepEqual(grip(b, { at: [50, 50] }), []);
  assert.deepEqual(b.commits.at(-1), { part: "plot", to: "arg.plot.dot#0:0.at", value: [50, 50] });
});

test("a drag taken from the page (page.grab, in the part's own frame) that a scrub dropped releases nothing", async () => {
  const b = await fixture();
  const g = b.session.page.grips().find((x) => x.part === "plot" && x.index === 0);
  assert.deepEqual(g.at, [40, 50], "the Grip's point is in its part's frame");
  const drag = b.session.page.grab({ part: "plot", grip: "move", index: 0 }, g.at);
  drag.move([g.at[0] + 5, g.at[1] + 2]);
  b.f.tick(32);
  assert.deepEqual(at0(b), [45, 52], "what must still work: the drag previews");
  b.session.scrub(0.016);
  assert.equal(drag.release(), null);
  assert.deepEqual(b.commits, []);
});

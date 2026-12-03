// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// The view contract on the host (project/2026-11-29-view-contract-draft.md, leaf hGVLvu), on the fixture workbench of
// two real packages (examples/views: dots and badge, neither a founding example) loaded as the page loads
// them: each placed view's snapshot in the draft's shape, set when the shown instant changes; a view's wb-control,
// wb-param, wb-edit and wb-grip, checked and logged for the view's own part; a stack's placement from the frame edge;
// and a view that throws, listed once while its part falls back to its text.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset } from "../../../core/load.js";
import { createSession } from "../session.js";
import { createViewFeed, placedViews, VIEW_EVENTS } from "../view-feed.js";
import { stackStyle, labelOf } from "../view-layout.js";
import { ELEMENT_EVENTS } from "../element-events.js";
import { PAGE_VIEW_CODES, PAGE_CODES } from "../../codes.js";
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

/** The fixture as the page runs it: loaded, a session, two frames in. */
async function fixture(o = {}) {
  const loaded = o.preset
    ? await loadPreset({ packages: { dots: PACKAGES.dots }, package: "dots", example: "examples/two.js" }, env)
    : await loadWorkbench({ packages: PACKAGES, glue: GLUE }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames();
  const commits = [], staged = [];
  const session = createSession(loaded, { requestFrame: f.requestFrame, onCommit: (c) => commits.push(c), onStage: (ds) => staged.push(...ds) });
  session.start(); f.tick(0); f.tick(16);
  return { loaded, session, f, commits, staged, log: (kind) => session.page.run.log.inputs.filter((e) => e.kind === kind) };
}
const seconds = (T) => { const [n, d = "1"] = String(T).split("/"); return Number(n) / Number(d); };

// Changed 2026-11-29 (leaf E2Ro1W): the page draws nothing, so the diagnostic for a composition with nothing to draw
// retired; what is asserted now is that the page lists nothing at all for a layout.
test("the fixture builds: its layout is the glue's, and the page lists no diagnostic for it", async () => {
  const b = await fixture();
  const layout = b.session.layout;
  assert.equal(layout.kind, "split");
  assert.deepEqual(layout.items.map((n) => n.kind), ["stack", "tabs"]);
  assert.deepEqual(placedViews(layout).map((v) => `${v.part}.${v.view}`), ["plot.field", "note.label", "plot.table"]);
  assert.deepEqual(b.session.page.status().page, [], "a layout is something to show");
});

test("a view's snapshot has the draft's shape: T, state, params, ranges, outputs, reads, grips, frame and status, frozen", async () => {
  const b = await fixture();
  const snap = b.session.viewSnapshot("plot", "field");
  assert.deepEqual(Object.keys(snap), ["T", "state", "params", "ranges", "outputs", "reads", "grips", "frame", "status"]);
  assert.equal(snap.T, b.session.page.run.seconds);
  assert.equal(snap.state, b.session.page.run.state("plot"), "the part's committed state itself");
  assert.deepEqual(snap.params, {});
  assert.deepEqual(snap.ranges, {});
  assert.deepEqual(snap.outputs, { poked: 0 });
  assert.deepEqual(snap.reads, { count: 2, widest: 10 });
  assert.deepEqual(snap.grips, [
    { id: "move", index: 0, kind: "translate", label: "position", at: [40, 50], disabled: false },
    { id: "move", index: 1, kind: "translate", label: "position", at: [120, 30], disabled: false },
  ]);
  assert.deepEqual(snap.frame, { name: "u", extent: { min: [0, 0], max: [200, 100] } });
  assert.deepEqual(snap.status, { paused: false, live: true });
  for (const v of [snap, snap.reads, snap.grips, snap.grips[0], snap.grips[0].at, snap.frame, snap.frame.extent, snap.status, snap.outputs]) assert.ok(Object.isFrozen(v));
  // a view with no frame has none, and no Grips: a Grip's point is in a frame
  const table = b.session.viewSnapshot("plot", "table");
  assert.equal(table.frame, null);
  assert.deepEqual(table.grips, []);
  assert.deepEqual(table.reads.total, { dots: 2, poked: 0 });
  assert.equal(table.reads.rows.length, 2);
  // another part's view shows its own part: its state, its frame, its reads
  const label = b.session.viewSnapshot("note", "label");
  assert.deepEqual(label.state, { n: 0, beats: label.state.beats });
  assert.deepEqual(label.frame, { name: "c", extent: { min: [0, 0], max: [10, 5] } });
  assert.deepEqual(label.reads, { shown: 0, loud: false });
  assert.equal(b.session.viewSnapshot("plot", "nothing"), null);
});

test("wb-control from a view: checked against the Control, stamped from the DOM time it passes, and it reaches the run", async () => {
  const b = await fixture();
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 }, time: 20 }), []);
  const sent = b.log("control").at(-1);
  assert.deepEqual([sent.name, sent.value], ["plot.poke", { value: 1 }]);
  assert.equal(seconds(sent.T), 0.02, "the frame at 16 ms was T = 0.016, so a DOM time of 20 ms is T = 0.02");
  b.f.tick(100); b.f.tick(300);
  assert.equal(b.session.viewSnapshot("plot", "field").state.poked, 1);
  assert.equal(b.session.viewSnapshot("plot", "field").outputs.poked, 1);
  assert.equal(b.session.viewSnapshot("note", "label").reads.shown, 1, "and over the wire, the other package's view");
  // the refusals are the kit's own
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "prod", value: { value: 1 } }).map((d) => d.code), ["N013"]);
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: "hard" } }).map((d) => d.code), ["N012"]);
});

test("a wb-control whose time is not a finite number is stamped at receipt, and later inputs still land", async () => {
  // a view that computes its time wrongly (a timeStamp minus undefined) must not poison the page's stamps
  for (const time of [NaN, Infinity, -Infinity]) {
    const b = await fixture();
    assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 }, time }), [], String(time));
    assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 2 } }), [], `after ${time}`);
    for (const e of b.log("control")) assert.ok(Number.isFinite(seconds(e.T)), `a logged T is ${e.T}`);
    b.f.tick(100); b.f.tick(300);
    assert.equal(b.session.viewSnapshot("plot", "field").state.poked, 3, String(time));
  }
});

test("wb-edit and wb-param from a view are its own part's, whatever the page shows", async () => {
  const b = await fixture();
  assert.equal(b.loaded.composed.show, null);
  assert.deepEqual(b.session.viewEvent("plot", "wb-edit", { to: "arg.plot.dot#0:0.r", value: 7 }), []);
  assert.deepEqual(b.commits, [{ part: "plot", to: "arg.plot.dot#0:0.r", value: 7 }], "a commit is handed on, to be written into the text");
  assert.equal(b.log("rebuild").at(-1).part, "plot");
  b.f.tick(48);
  assert.equal(b.session.viewSnapshot("plot", "field").state.dots[0].r, 7);
  assert.equal(b.session.viewSnapshot("plot", "field").reads.widest, 10);
  // a preview is built once a frame and commits nothing
  assert.deepEqual(b.session.viewEvent("plot", "wb-edit", { to: "arg.plot.dot#0:0.r", value: 12, phase: "preview" }), []);
  b.f.tick(64);
  assert.equal(b.session.viewSnapshot("plot", "field").reads.widest, 12);
  assert.equal(b.commits.length, 1);
  // the refusal names the view's part, not the shown one
  const no = b.session.viewEvent("note", "wb-param", { param: "gain", value: 1 });
  assert.deepEqual(no.map((d) => d.code), ["H011"]);
  assert.match(no[0].message, /part note/);
  assert.deepEqual(b.session.viewEvent("plot", "wb-edit", { to: "arg.plot.dot#0:0.r", value: 400 }).map((d) => d.code), ["H012"], "the slot's own check applies");
});

test("wb-grip: the host computes the Grip's value from the point, previews through the log, and commits on release", async () => {
  const b = await fixture();
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 0, at: [40, 50], phase: "preview" }), [], "the drag begins");
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 0, at: [45, 52], phase: "preview" }), []);
  b.f.tick(32);
  assert.deepEqual(b.log("rebuild").at(-1).record.dot[0].at, [45, 52], "a preview is a logged rebuild");
  assert.deepEqual(b.session.viewSnapshot("plot", "field").grips[0].at, [45, 52], "and the handle's point follows the state");
  assert.deepEqual(b.commits, []);
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 0, at: [50, 50], phase: "commit" }), []);
  assert.deepEqual(b.commits, [{ part: "plot", to: "arg.plot.dot#0:0.at", value: [50, 50] }]);
  // a commit alone is a whole drag, from the Grip's own point: its range is the target's (a dot's x and y are 0 to 200)
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 1, at: [900, 30] }), []);
  assert.deepEqual(b.commits.at(-1), { part: "plot", to: "arg.plot.dot#1:0.at", value: [200, 30] }, "clamped to the Grammar's bounds");
  // refusals: a Grip the part lacks, and a detail that is not a point and a phase
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "spin", at: [1, 1] }).map((d) => d.code), ["H011"]);
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 9, at: [1, 1] }).map((d) => d.code), ["H011"]);
  assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "move", at: "here" }).map((d) => d.code), ["N012"]);
  assert.deepEqual(b.session.viewEvent("note", "wb-grip", { grip: "move", at: [1, 1] }).map((d) => d.code), ["H011"], "the Grips are the view's own part's");
});

test("the view events are the three a custom element stage has, and wb-grip; the view codes are their own table", () => {
  assert.deepEqual(VIEW_EVENTS, [...ELEMENT_EVENTS, "wb-grip"]);
  assert.deepEqual(Object.keys(PAGE_VIEW_CODES), ["H015", "H016", "H018", "H019"]);
  for (const c of Object.keys(PAGE_VIEW_CODES)) assert.ok(!Object.hasOwn(PAGE_CODES, c), c);
});

test("a stack's placement comes from the frame edge and the extents in force; its CSS is a size and one transform", async () => {
  const b = await fixture();
  const plan = b.session.stack(b.session.layout.items[0]);
  assert.equal(plan.ok, true);
  assert.deepEqual(plan.box, { min: [0, 0], max: [200, 100] });
  // the badge's 10 by 5 cells at ten units a cell, its corner at the field's center: the lower right quarter
  assert.deepEqual(plan.items, [{ left: 0, top: 0, width: 1, height: 1, flip: [false, false] }, { left: 0.5, top: 0.5, width: 0.5, height: 0.5, flip: [false, false] }]);
  assert.deepEqual(stackStyle(plan.items[1]), { width: "50%", height: "50%", transform: "translate(100%, 100%) scale(1, 1)" });
  assert.deepEqual(stackStyle({ left: 10 / 320, top: 0.1, width: 0.25, height: 0.25, flip: [false, true] }), { width: "25%", height: "25%", transform: "translate(12.5%, 40%) scale(1, -1)" });
  assert.equal(labelOf(b.session.layout.items[0]), "Field + Badge");
  assert.equal(labelOf(b.session.layout.items[1].items[1]), "controls");
});

test("the feed sets a view's snapshot when the shown instant changes, and not again until it does", async () => {
  const b = await fixture();
  const got = [];
  const feed = createViewFeed({ session: b.session, views: placedViews(b.session.layout), deliver: (v, snap) => got.push([`${v.part}.${v.view}`, snap.T]), report: (r) => b.staged.push(r) });
  feed.flush();
  assert.deepEqual(got.map((g) => g[0]), ["plot.field", "note.label", "plot.table"]);
  feed.flush();
  assert.equal(got.length, 3, "nothing changed: nothing is set");
  b.f.tick(200);
  feed.flush();
  assert.equal(got.length, 6, "the instant moved: each view once");
  b.session.pause();
  feed.flush();
  assert.equal(got.length, 9, "paused is part of what is shown");
  feed.flush();
  assert.equal(got.length, 9);
  // scrubbed back: the same views, not live
  b.session.scrub(0.05);
  feed.flush();
  assert.equal(got.length, 12);
  assert.deepEqual(b.session.viewSnapshot("plot", "field").status, { paused: true, live: false });
});

test("a view that throws is listed once with H015, and its part falls back to its text until the next rebuild", async () => {
  const b = await fixture();
  let broken = true;
  const said = [];
  const got = [];
  const feed = createViewFeed({
    session: b.session, views: placedViews(b.session.layout), report: (r) => said.push(r),
    deliver: (v, snap) => { if (v.view === "field" && broken) throw new Error("no viewBox"); got.push(`${v.part}.${v.view}@${snap.T}`); },
  });
  feed.flush();
  assert.deepEqual(said.map((r) => [r.code, r.severity]), [["H015", "error"]]);
  assert.match(said[0].message, /plot\.view\.field/);
  assert.match(said[0].message, /no viewBox/);
  assert.equal(feed.failed({ part: "plot", view: "field" }), true);
  assert.equal(feed.failed({ part: "plot", view: "table" }), false, "the part's other view goes on");
  assert.equal(feed.text({ part: "plot", view: "field" }), "poked 0\ndot 0: r 6 at (40, 50)\ndot 1: r 10 at (120, 30)");
  b.f.tick(100);
  feed.flush();
  assert.equal(said.length, 1, "said once, and not delivered again while it stands");
  assert.ok(!got.some((g) => g.startsWith("plot.field")));
  // the next rebuild gives the element another chance: the run never stopped for it
  broken = false;
  assert.deepEqual(b.session.viewEvent("plot", "wb-edit", { to: "arg.plot.dot#0:0.r", value: 7 }), []);
  b.f.tick(120);
  feed.flush();
  assert.equal(feed.failed({ part: "plot", view: "field" }), false);
  assert.ok(got.some((g) => g.startsWith("plot.field")));
  // a module that did not load is the same failure, said by the host through the feed
  feed.fail({ part: "note", view: "label" }, "its module did not load");
  assert.deepEqual(said.map((r) => r.code), ["H015", "H015"]);
  assert.equal(feed.failed({ part: "note", view: "label" }), true);
});

test("a snapshot that cannot be built is the view's failure (H015, its text), never a throw out of the frame", async () => {
  const b = await fixture();
  let broken = true;
  const said = [], got = [];
  // the session's own throw: something a snapshot is built from threw for this Program
  const session = { ...b.session, viewSnapshot: (part, view) => { if (view === "field" && broken) throw new Error("the UI did not compile"); return b.session.viewSnapshot(part, view); } };
  const feed = createViewFeed({ session, views: placedViews(b.session.layout), report: (r) => said.push(r), deliver: (v) => got.push(`${v.part}.${v.view}`) });
  assert.doesNotThrow(() => feed.flush());
  assert.deepEqual(got, ["note.label", "plot.table"], "the other views are still set");
  assert.deepEqual(said.map((r) => r.code), ["H015"]);
  assert.match(said[0].message, /plot\.view\.field could not be handed a snapshot: the UI did not compile/);
  assert.doesNotMatch(said[0].fix ?? "", /setter/, "the element did nothing wrong");
  assert.equal(feed.failed({ part: "plot", view: "field" }), true);
  feed.flush();
  assert.equal(said.length, 1);
  // not dropped to text for good: the part's next rebuild is another chance
  broken = false;
  assert.deepEqual(b.session.viewEvent("plot", "wb-edit", { to: "arg.plot.dot#0:0.r", value: 7 }), []);
  b.f.tick(120);
  feed.flush();
  assert.equal(feed.failed({ part: "plot", view: "field" }), false);
  assert.ok(got.includes("plot.field"));
});

test("a view with no element (its module never loaded) stays failed past a rebuild, so its place keeps showing the part's text as it is now", async () => {
  const b = await fixture();
  const said = [];
  const mounted = new Set(["plot.table", "note.label"]);
  const feed = createViewFeed({ session: b.session, views: placedViews(b.session.layout), report: (r) => said.push(r), deliver: () => {}, ready: (v) => mounted.has(`${v.part}.${v.view}`) });
  feed.fail({ part: "plot", view: "field" }, "has a module, ./dots-field.js, that did not load");
  feed.flush();
  assert.equal(feed.failed({ part: "plot", view: "field" }), true);
  assert.deepEqual(b.session.viewEvent("plot", "wb-edit", { to: "arg.plot.dot#0:0.r", value: 7 }), []);
  b.f.tick(48);
  feed.flush();
  assert.equal(feed.failed({ part: "plot", view: "field" }), true, "a rebuild cannot give a chance to an element that does not exist");
  assert.match(feed.text({ part: "plot", view: "field" }), /dot 0: r 7/);
  assert.equal(said.length, 1);
  // a view that is only still loading was never failed, and is not made so
  mounted.delete("plot.table");
  feed.flush();
  assert.equal(feed.failed({ part: "plot", view: "table" }), false);
});

test("a read that fails is an error at its key, listed once with H016", async () => {
  const b = await fixture();
  // the fixture's reads are total, so stand a failing read in for one through the compiled UI
  const compiled = b.session.compiledOf("plot");
  const reads = compiled.reads;
  compiled.reads = (view, s, $) => (view === "field" ? { ...reads(view, s, $), widest: { error: "it threw" } } : reads(view, s, $));
  const snap = b.session.viewSnapshot("plot", "field");
  assert.deepEqual(snap.reads, { count: 2, widest: { error: "it threw" } });
  b.session.viewSnapshot("plot", "field");
  assert.deepEqual(b.staged.map((d) => [d.code, d.severity]), [["H016", "error"]]);
  assert.match(b.staged[0].message, /plot\.view\.field's read 'widest'/);
  assert.match(b.staged[0].message, /it threw/);
});

test("a package shown alone: its UI's layout is the page's, and its views' events are the shown part's", async () => {
  const b = await fixture({ preset: true });
  assert.equal(b.loaded.composed.show, "plot");
  assert.deepEqual(placedViews(b.session.layout).map((v) => `${v.part}.${v.view}`), ["plot.field", "plot.table"]);
  assert.equal(b.session.layout.kind, "split");
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 2 } }), []);
  b.f.tick(100); b.f.tick(300);
  assert.equal(b.session.viewSnapshot("plot", "table").reads.total.poked, 2);
});

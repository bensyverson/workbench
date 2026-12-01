// @ts-nocheck: loaded workbenches, sessions and the stand-in DOM are generated, which TypeScript cannot follow here.
// The drag on a loaded workbench (project/2026-11-30-view-drag-draft.md), on examples/drag (a reading list on shelves
// and trucks in a yard, no founding example): the load check judges what the markup can send, the host gives a view its
// record Controls' fields and tells it when the run moved under it, and the fuzzer drags what the markup declares.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../../../core/load.js";
import { createSession } from "../session.js";
import { renderDiagnostics, loadRenders } from "../view-check.js";
import { fuzzWorkbench, formatFailure, interactionKinds } from "../view-fuzz.js";
import { frames } from "../../fixtures/bench.js";
import { plant } from "../fixtures/render-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../examples/drag/${p}`, import.meta.url));
const PACKAGES = { shelf: readPackageDir(dir("shelf")), yard: readPackageDir(dir("yard")) };
const GLUE = { path: "workbench.js", text: readFileSync(dir("workbench.js"), "utf8") };

const load = async (changes = {}) => {
  const packages = { ...PACKAGES };
  for (const [pkg, [file, change]] of Object.entries(changes)) packages[pkg] = await plant(packages[pkg], file, change);
  return loadWorkbench({ packages, glue: GLUE }, env);
};
const found = (loaded) => loaded.diagnostics.filter((d) => d.severity === "error" || d.code.startsWith("W")).map((d) => `${d.code} ${d.message}`);
const codes = (loaded) => [...new Set(loaded.diagnostics.filter((d) => d.code.startsWith("W")).map((d) => d.code))];

test("the fixture's drags load clean: a book to a shelf, and a truck to a point", async () => {
  const loaded = await load();
  assert.deepEqual(found(loaded), []);
  const { renders } = await loadRenders(loaded, env.importUrl);
  const session = createSession(loaded, { requestFrame: () => 0 });
  for (const [key, render] of Object.entries(renders)) {
    const [part, , view] = key.split(".");
    session.start();
    const markup = render(session.viewSnapshot(part, view) ?? { state: { books: [], trucks: [] } });
    assert.match(markup, /wb-drag="move"/, key);
  }
});

test("the load check judges every record the markup can send, by the host's own judge", async () => {
  // the truck's point has no default, and a handle with no wb-point and no target cannot give it
  const noPoint = await load({ yard: ["yard-lot.js", (t) => t.replace(' wb-point="to"', "")] });
  assert.deepEqual(codes(noPoint), ["W012"]);
  assert.match(found(noPoint)[0], /'to' has no default/);
  const wrongType = await load({ shelf: ["shelf-list.js", (t) => t.replace(`wb-over='{"shelf":\${at}}'`, `wb-over='{"shelf":"\${at}"}'`)] });
  assert.deepEqual(codes(wrongType), ["W009"]);
  assert.match(found(wrongType)[0], /N012/);
  const wrongField = await load({ yard: ["yard-lot.js", (t) => t.replace('wb-point="to"', 'wb-point="at"')] });
  assert.deepEqual(codes(wrongField), ["W005"]);
});

async function running() {
  const loaded = await load();
  const f = frames();
  const session = createSession(loaded, { requestFrame: f.requestFrame, onProblem: (m) => assert.fail(m) });
  session.start();
  let ms = 0;
  const run = (n = 4) => { for (let i = 0; i < n; i++) f.tick((ms += 50)); };
  run();
  return { loaded, session, run };
}

test("the host gives a view the fields of its part's record Controls", async () => {
  const { session } = await running();
  assert.deepEqual(session.controlRecords("list"), { move: { fields: ["id", "shelf", "phase"], required: ["id"] } });
  assert.deepEqual(session.controlRecords("lot"), { move: { fields: ["id", "to", "phase"], required: ["id", "to"] } });
  assert.deepEqual(session.controlRecords("nobody"), {});
});

test("a scrub, a seek and a new text each count as a drop of what is held", async () => {
  const { loaded, session, run } = await running();
  const was = session.drops;
  run();
  assert.equal(session.drops, was, "playing drops nothing");
  session.scrub(0.05);
  session.seek(0.2);
  session.install(loaded);
  assert.equal(session.drops, was + 3);
});

test("a drag's cancel after a scrub is logged and replays", async () => {
  const { session, run } = await running();
  const send = (value, phase) => session.viewEvent("lot", "wb-control", { control: "move", value, phase }, "lot");
  assert.deepEqual(send({ id: 1, to: [50, 50], phase: "preview" }, "preview"), []);
  run();
  assert.equal(session.page.run.state("lot").trucks[0].x, 50);
  session.scrub(session.page.run.seconds - 0.05);
  assert.deepEqual(send({ id: 1, to: [50, 50], phase: "cancel" }, "commit"), []);
  session.resume();
  run();
  const truck = session.page.run.state("lot").trucks[0];
  assert.deepEqual([truck.x, truck.y], [20, 20], "the step put it back");
  assert.equal(session.page.run.log.inputs.filter((e) => e.kind === "control").at(-1).value.phase, "cancel");
});

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.style = { setProperty() {} }; this.listeners = {}; this.parentNode = null; this.classList = { toggle() {} }; this.dropped = 0; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { for (const x of c) { this.children.push(x); if (x instanceof FakeNode) x.parentNode = this; } }
  replaceChildren() { this.children = []; }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
  drop() { this.dropped++; }
}

test("the stage hands a view its record Controls' fields, and tells it when the run moved under it", async () => {
  globalThis.Node = FakeNode;
  globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }) };
  globalThis.customElements = { get: () => true };
  const { createViewStage } = await import("../view-stage.js");
  const records = { move: { fields: ["id"], required: ["id"] } };
  const session = { viewInstant: () => [], viewSnapshot: () => null, recordOf: () => ({}), partText: () => "", viewEvent: () => [], controlRecords: (part) => (part === "list" ? records : {}), drops: 0, keepingLater: (fn) => fn() };
  const box = new FakeNode("div");
  const leaf = { kind: "view", part: "list", view: "list", label: "List", element: "wb-view", module: "view.js", render: "view.js" };
  const stage = createViewStage({ box, layout: leaf, session, moduleUrl: () => ({ url: "x" }), importModule: async () => ({ render: () => "<div/>" }), listed: () => {}, generated: () => null, live: () => true });
  await new Promise((r) => setTimeout(r, 0));
  const el = box.children.flatMap(function find(n) { return n instanceof FakeNode ? [n, ...n.children.flatMap(find)] : []; }).find((n) => n.listeners["wb-control"]);
  assert.deepEqual(el.records, records);
  stage.frame();
  assert.equal(el.dropped, 0);
  session.drops = 1;
  stage.frame();
  stage.frame();
  assert.equal(el.dropped, 1);
});

test("the fuzzer drags what the markup declares: previews, outside, commits and cancels, to targets and points", async () => {
  const loaded = await load();
  const { renders } = await loadRenders(loaded, env.importUrl);
  assert.deepEqual(interactionKinds(loaded).fuzzed, ["list wb-control move (record)", "lot wb-control move (record)"]);
  const result = fuzzWorkbench(loaded, { seed: 3, steps: 120, renders });
  assert.equal(result.failure, null, result.failure ? formatFailure(result) : "");
  const sent = (part) => result.interactions.filter((i) => i.part === part && i.valid).map((i) => i.detail.value);
  const list = sent("list"), lot = sent("lot");
  assert.deepEqual([...new Set(list.map((v) => v.phase))].filter(Boolean).sort(), ["cancel", "commit", "outside", "preview"]);
  assert.ok(list.some((v) => !("phase" in v)), "and the click the same element declares");
  assert.ok(new Set(list.map((v) => v.shelf).filter((x) => x !== undefined)).size === 3, "every shelf is a target");
  assert.ok(lot.some((v) => v.phase === "commit") && new Set(lot.map((v) => v.to.join())).size > 5, "points across the yard");
  assert.ok(result.interactions.some((i) => !i.valid), "and invalid records");
  assert.deepEqual(fuzzWorkbench(loaded, { seed: 3, steps: 120, renders }).interactions, result.interactions, "a seed gives one run");
});

test("planted: a step that throws on a drag's cancel is found by the fuzzer", async () => {
  const loaded = await load({ yard: ["yard.runtime.js", (t) => t.replace('if (r.phase === "outside")', 'if (r.phase === "cancel") throw new Error("planted");\n  if (r.phase === "outside")')] });
  const { renders } = await loadRenders(loaded, env.importUrl);
  const result = fuzzWorkbench(loaded, { seed: 3, steps: 200, renders });
  assert.ok(result.failure, "found");
  assert.equal(result.failure.code, "N004");
});

test("the stage drops only a view the kit draws from markup: a custom element's own drop is not the kit's to call", async () => {
  globalThis.Node = FakeNode;
  globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }) };
  globalThis.customElements = { get: () => true };
  const { createViewStage } = await import("../view-stage.js");
  const session = { viewInstant: () => [], viewSnapshot: () => null, recordOf: () => ({}), partText: () => "", viewEvent: () => [], controlRecords: () => ({}), drops: 0, keepingLater: (fn) => fn() };
  const box = new FakeNode("div");
  const leaf = { kind: "view", part: "list", view: "list", label: "List", element: "sample-rack", module: "rack.js" };
  const stage = createViewStage({ box, layout: leaf, session, moduleUrl: () => ({ url: "x" }), importModule: async () => ({}), listed: () => {}, generated: () => null, live: () => true });
  await new Promise((r) => setTimeout(r, 0));
  const el = box.children.flatMap(function find(n) { return n instanceof FakeNode ? [n, ...n.children.flatMap(find)] : []; }).find((n) => n.listeners["wb-control"]);
  session.drops = 1;
  stage.frame();
  assert.equal(el.dropped, 0);
});

test("the fuzzer says which record Control it sent nothing for, since its markup declared no click or drag", async () => {
  const loaded = await load();
  const { renders } = await loadRenders(loaded, env.importUrl);
  const bare = { ...renders, "lot.view.lot": () => "<svg/>" };
  const result = fuzzWorkbench(loaded, { seed: 3, steps: 40, renders: bare });
  assert.equal(result.failure, null, result.failure ? formatFailure(result) : "");
  assert.deepEqual(result.skipped.filter((s) => /record/.test(s)).map((s) => s.split(":")[0]), ["lot wb-control move (record)"]);
  assert.deepEqual(fuzzWorkbench(loaded, { seed: 3, steps: 40, renders }).skipped.filter((s) => /record/.test(s)), []);
});

test("the fuzzer drops nothing on the dragged thing's own wb-over, as the shell does not, and does on its neighbors'", async () => {
  // each book a target of its own, with a shelf no column has: the book dragged can land by another, never by itself
  const loaded = await load({ shelf: ["shelf-list.js", (t) => t.replace(`wb-phase="phase" style=`, `wb-phase="phase" wb-over='{"shelf":\${100 + b.id}}' style=`)] });
  const { renders } = await loadRenders(loaded, env.importUrl);
  const dragged = [3, 4, 5].flatMap((seed) => fuzzWorkbench(loaded, { seed, steps: 120, renders }).interactions)
    .filter((i) => i.part === "list" && i.valid && i.detail.value.phase !== undefined).map((i) => i.detail.value);
  assert.ok(dragged.some((v) => v.shelf >= 100), "another book is a target");
  assert.deepEqual(dragged.filter((v) => v.shelf === 100 + v.id), []);
});

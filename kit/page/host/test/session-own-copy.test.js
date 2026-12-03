// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// A part's own copy of a shared Control, as a person plays it: the FM synth voice played twice (voice-fixture.js),
// `b` with its own copy of the text Control `tag` and of the number Control `depth`. The forms, each face's events,
// keys' absence, replay and scrub.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadWorkbench } from "../../../core/load.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { renderDiagnostics } from "../view-check.js";
import { voicePackage, duoGlue } from "./voice-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};

const COPIES = [
  ".wire(page.out.depth, a.in.depth)", '.wire(page.out["b.depth"], b.in.depth)',
  ".wire(page.out.tag, a.in.tag)", '.wire(page.out["b.tag"], b.in.tag)',
];

async function session(wires = COPIES, change = (p) => p) {
  const loaded = await loadWorkbench({ packages: { voice: change(await voicePackage()) }, glue: { path: "workbench.js", text: duoGlue(wires) } }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames();
  const s = createSession(loaded, { requestFrame: f.requestFrame });
  s.start(); f.tick(0); f.tick(16);
  let ms = 100;
  const run = () => { f.tick(ms); f.tick(ms + 200); ms += 400; };
  return { loaded, session: s, run, state: (part) => s.page.run.state(part) };
}
const read = (b) => ["a", "b"].map((p) => [b.state(p).depth, b.state(p).tag]);

test("the controls view has a form for each Control, each tagged with its part, and each plays its own part alone", async () => {
  const b = await session();
  assert.deepEqual(b.session.forms().filter((f) => !f.local).map((f) => [f.name, f.part, f.label]), [["depth", "a", "Depth"], ["tag", "a", "Tag"], ["b.depth", "b", "Depth"], ["b.tag", "b", "Tag"]]);
  b.session.control("tag", { value: "left" });
  b.session.control("b.tag", { value: "rght" });
  b.session.control("b.depth", { value: 7 });
  b.run();
  assert.deepEqual(read(b), [[0, "left"], [7, "rght"]]);
});

test("each face's wb-control reaches its own part's Control, by the name the UI declares", async () => {
  const b = await session();
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "depth", value: { value: 2 } }), []);
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "depth", value: { value: 9 } }), []);
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "tag", value: { value: "bee" } }), []);
  b.run();
  assert.deepEqual(read(b), [[2, ""], [9, "bee"]]);
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "b.depth", value: { value: 1 } }).map((d) => d.code), ["N013"]);
});

test("the copy is checked against its declaration as any Control is", async () => {
  const b = await session();
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "depth", value: { value: 11 } }).map((d) => d.code), ["N012"]);
  assert.deepEqual(b.session.control("b.tag", { value: "too long" }).map((d) => d.code), ["N012"]);
});

test("replay and scrub keep the two values apart", async () => {
  const b = await session();
  b.session.control("depth", { value: 3 });
  b.session.control("b.depth", { value: 4 });
  b.run();
  const mid = b.session.page.run.seconds;
  b.session.control("b.depth", { value: 8 });
  b.run();
  const end = b.session.page.run.seconds;
  assert.deepEqual(read(b).map((r) => r[0]), [3, 8]);
  assert.deepEqual(b.session.page.run.log.inputs.filter((e) => e.kind === "control").map((e) => e.name), ["depth", "b.depth", "b.depth"]);
  b.session.scrub(mid);
  assert.deepEqual(read(b).map((r) => r[0]), [3, 4]);
  b.session.scrub(0);
  assert.deepEqual(read(b).map((r) => r[0]), [0, 0]);
  b.session.scrub(end);
  assert.deepEqual(read(b).map((r) => r[0]), [3, 8]);
});

test("when the first part takes the copy, the shared Control's form is the sharing part's", async () => {
  const b = await session(['.wire(page.out["a.depth"], a.in.depth)', ".wire(page.out.depth, b.in.depth)"]);
  assert.deepEqual(b.session.forms().filter((f) => !f.local).map((f) => [f.name, f.part]), [["a.depth", "a"], ["a.tag", "a"], ["depth", "b"], ["b.tag", "b"]]);
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "depth", value: { value: 6 } }), []);
  b.run();
  assert.deepEqual(read(b).map((r) => r[0]), [6, 0]);
});

test("a form of a Control two parts share names both; a part's own names none", async () => {
  const b = await session([".wire(page.out.depth, a.in.depth)", ".wire(page.out.depth, b.in.depth)"]);
  assert.deepEqual(b.session.forms().filter((f) => !f.local).map((f) => [f.name, f.sharedBy ?? null]), [["depth", ["a", "b"]], ["a.tag", null], ["b.tag", null]]);
});

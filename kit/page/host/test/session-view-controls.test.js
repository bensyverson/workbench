// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// Which Controls a view's wb-control reaches (issue 0LzVlH, from reviewer-view-97's probe P4): only the ones its own
// part's UI declares, and a shared one only when a wire carries it to that part. The serve-beyond case is an FM synth
// voice played twice (voice-fixture.js): each face's knob reaches its own voice. What does not change: the generated
// controls view, a device and a custom element stage reach a shared Control by its name (the 2026-11-27 ruling).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../load.js";
import { createSession } from "../session.js";
import { fakeContext, frames } from "../../fixtures/bench.js";
import { voicePackage, duoGlue } from "./voice-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), compose: kit("compose/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
};
const dir = (p) => fileURLToPath(new URL(`../../../../examples/views/${p}`, import.meta.url));

async function session(packages, glueText) {
  const loaded = await loadWorkbench({ packages, glue: { path: "workbench.js", text: glueText } }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames();
  const commits = [], staged = [];
  const s = createSession(loaded, { context: fakeContext(), requestFrame: f.requestFrame, onCommit: (c) => commits.push(c), onStage: (ds) => staged.push(...ds) });
  s.start(); f.tick(0); f.tick(16);
  return { loaded, session: s, f, commits, staged, log: (kind) => s.page.run.log.inputs.filter((e) => e.kind === kind), run: () => { f.tick(100); f.tick(300); } };
}
const duo = async (wires) => session({ voice: await voicePackage() }, duoGlue(wires));
const state = (b, part) => b.session.page.run.state(part);

test("two voices, the shared depth wired to a only: a's face sends it, and b's is refused with N013 naming b and what b's UI declares", async () => {
  const b = await duo();
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "depth", value: { value: 3 } }), [], "a shared Control that is wired to the view's part");
  const no = b.session.viewEvent("b", "wb-control", { control: "depth", value: { value: 7 } });
  assert.deepEqual(no.map((d) => d.code), ["N013"]);
  assert.match(no[0].message, /part b/);
  assert.match(no[0].message, /no wire carries/);
  assert.match(no[0].message, /cutoff, depth, tag|depth, tag, cutoff/, "what b's UI does declare");
  b.run();
  assert.deepEqual([state(b, "a").depth, state(b, "a").sent, state(b, "b").sent], [3, 1, 0], "b's knob did not play a's voice");
  assert.equal(b.log("control").length, 1);
});

test("two voices, the shared depth wired to both: either face sends it, and it is one Control, shared by name", async () => {
  const b = await duo([".wire(page.out.depth, a.in.depth)", ".wire(page.out.depth, b.in.depth)"]);
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "depth", value: { value: 4 } }), []);
  b.run();
  assert.deepEqual([state(b, "a").depth, state(b, "b").depth], [4, 4]);
});

test("two voices: each face's own knob (a Control with to) reaches only its own voice", async () => {
  const b = await duo();
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "cutoff", value: { value: 500 } }), []);
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "cutoff", value: { value: 900 } }), []);
  assert.deepEqual([b.session.page.run.params("a").cutoff, b.session.page.run.params("b").cutoff], [500, 900]);
  assert.deepEqual(b.commits, [{ part: "a", to: "param.cutoff", value: 500 }, { part: "b", to: "param.cutoff", value: 900 }]);
});

test("a name another part scoped is never reachable from a view, nor is the view's own by its page name", async () => {
  const b = await duo();
  const other = b.session.viewEvent("a", "wb-control", { control: "b.cutoff", value: { value: 30 } });
  assert.deepEqual(other.map((d) => d.code), ["N013"]);
  assert.match(other[0].message, /part a/);
  assert.match(other[0].message, /does not declare/);
  assert.equal(b.session.page.run.params("b").cutoff, 880, "b's knob did not move");
  assert.deepEqual(b.commits, []);
  // a view names a Control as its part's UI declares it
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "a.cutoff", value: { value: 30 } }).map((d) => d.code), ["N013"]);
  assert.equal(b.session.page.run.params("a").cutoff, 440);
});

test("a view's wb-control for a Control nobody declares, or a name that is no string, is N013 and never throws", async () => {
  const b = await duo();
  for (const control of ["volume", "", "__proto__", "constructor", "toString", 5, null, undefined, {}, ["depth"]]) {
    let r;
    assert.doesNotThrow(() => { r = b.session.viewEvent("a", "wb-control", { control, value: { value: 1 } }); }, JSON.stringify(control));
    assert.deepEqual(r.map((d) => d.code), ["N013"], JSON.stringify(control));
  }
  assert.equal(b.log("control").length, 0);
});

test("a shared Control its part declares and no wire takes at all is refused from the view too (it is not the page's)", async () => {
  const b = await duo();
  const no = b.session.viewEvent("a", "wb-control", { control: "tag", value: { value: "ok" } });
  assert.deepEqual(no.map((d) => d.code), ["N013"]);
  assert.match(no[0].message, /no wire carries/);
});

test("unchanged: the generated controls view and a custom element stage reach a shared Control by its name", async () => {
  const b = await duo();
  // the form's path (session.control) and the stage's (session.element, no `of` part)
  assert.deepEqual(b.session.control("depth", { value: 2 }), []);
  assert.deepEqual(b.session.element("wb-control", { control: "depth", value: { value: 5 } }), []);
  assert.deepEqual(b.session.element("wb-control", { control: "b.cutoff", value: { value: 600 } }), [], "the stage names a Control by its page name, as before");
  b.run();
  assert.equal(state(b, "a").depth, 5);
  assert.equal(b.session.page.run.params("b").cutoff, 600);
  assert.deepEqual(b.session.element("wb-control", { control: "volume", value: { value: 1 } }).map((d) => d.code), ["N013"]);
});

test("the probe's case (P4): two parts of one package, poke wired to a only; b's view cannot poke a", async () => {
  const glue = `import { compose, page, split } from "kit/compose";
import { dots } from "dots";
export default () => {
  const a = dots("a").dot({ r: 6, at: [40, 50] });
  const b = dots("b").dot({ r: 6, at: [40, 50] });
  return compose("two").part(a).part(b)
    .wire(page.out.poke, a.in.poke)
    .show(split("row", [1, 1], a.view.field, b.view.field));
};`;
  const b = await session({ dots: readPackageDir(dir("dots")) }, glue);
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "poke", value: { value: 1 } }).map((d) => d.code), ["N013"]);
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "poke", value: { value: 1 } }), []);
  b.run();
  assert.deepEqual([state(b, "a").poked, state(b, "b").poked], [1, 0]);
});

test("the views fixture: a view of a part whose UI declares no Controls is refused, naming that it declares none", async () => {
  const b = await session({ dots: readPackageDir(dir("dots")), badge: readPackageDir(dir("badge")) }, readFileSync(dir("workbench.js"), "utf8"));
  const no = b.session.viewEvent("note", "wb-control", { control: "poke", value: { value: 1 } });
  assert.deepEqual(no.map((d) => d.code), ["N013"]);
  assert.match(no[0].message, /part note/);
  assert.match(no[0].message, /none/);
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 } }), []);
});

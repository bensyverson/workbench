// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// Which Controls a view's wb-control reaches (issue 0LzVlH, from reviewer-view-97's probe P4): only the ones its own
// part's UI declares, and a shared one only when a wire carries it to that part. The serve-beyond case is an FM synth
// voice played twice (voice-fixture.js): each face's knob reaches its own voice. What does not change: the generated
// controls view and a device reach a shared Control by its name (the 2026-11-27 ruling).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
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
const dir = (p) => fileURLToPath(new URL(`../../../../examples/views/${p}`, import.meta.url));

async function session(packages, glueText) {
  const loaded = await loadWorkbench({ packages, glue: { path: "workbench.js", text: glueText } }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames();
  const commits = [], staged = [];
  const s = createSession(loaded, { requestFrame: f.requestFrame, onCommit: (c) => commits.push(c), onStage: (ds) => staged.push(...ds) });
  s.start(); f.tick(0); f.tick(16);
  return { loaded, session: s, f, commits, staged, log: (kind) => s.page.run.log.inputs.filter((e) => e.kind === kind), run: () => { f.tick(100); f.tick(300); } };
}
const duo = async (wires) => session({ voice: await voicePackage() }, duoGlue(wires));
const state = (b, part) => b.session.page.run.state(part);

test("two voices, the shared depth wired to a only and hidden on b: a's face sends it, and b's send is dropped, quietly", async () => {
  const b = await duo();
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "depth", value: { value: 3 } }), [], "a shared Control that is wired to the view's part");
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "depth", value: { value: 7 } }), [], "the file took b's away");
  b.run();
  assert.deepEqual([state(b, "a").depth, state(b, "a").sent, state(b, "b").sent], [3, 1, 0], "b's knob did not play a's voice");
  assert.equal(b.log("control").length, 1);
  assert.deepEqual(b.staged, []);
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

test("a Control its part declares and no wire takes at all, its input hidden, is dropped from the view too: nothing is logged", async () => {
  const b = await duo();
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "tag", value: { value: "ok" } }), []);
  b.run();
  assert.deepEqual([state(b, "a").tag, b.log("control").length], ["", 0]);
});

test("a Control whose input another part's Control feeds is dropped from that part's view, and still sent by the owner's", async () => {
  const b = await duo(['.wire(page.out["b.depth"], a.in.depth)', '.wire(page.out["a.tag"], b.in.tag)']);
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "depth", value: { value: 3 } }), []);
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "tag", value: { value: "no" } }), []);
  assert.equal(b.log("control").length, 0);
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "tag", value: { value: "ok" } }), []);
  b.run();
  assert.deepEqual([state(b, "a").tag, state(b, "b").tag], ["ok", "ok"]);
});

test("unchanged: the generated controls view reaches a shared Control by its name, whichever part is wired", async () => {
  const b = await duo();
  assert.deepEqual(b.session.control("depth", { value: 5 }), []);
  assert.deepEqual(b.session.control("b.cutoff", { value: 600 }), [], "the form names a Control by its page name");
  b.run();
  assert.equal(state(b, "a").depth, 5);
  assert.equal(b.session.page.run.params("b").cutoff, 600);
  assert.throws(() => b.session.control("volume", { value: 1 }), /volume/);
});

test("the probe's case (P4): two parts of one package, poke wired to a and hidden on b; b's view cannot poke a", async () => {
  const glue = `import { workbench, page } from "kit/workbench";
import { dots } from "dots";
export default () => {
  const a = dots("a").dot({ r: 6, at: [40, 50] });
  const b = dots("b").dot({ r: 6, at: [40, 50] });
  return workbench("two").part(a).part(b)
    .wire(page.out.poke, a.in.poke).hide(b.in.poke)
    .show({ dir: "row", items: [{ share: 1, cell: a.view.field }, { share: 1, cell: b.view.field }] });
};`;
  const b = await session({ dots: readPackageDir(dir("dots")) }, glue);
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "poke", value: { value: 1 } }), []);
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "poke", value: { value: 1 } }), []);
  b.run();
  assert.deepEqual([state(b, "a").poked, state(b, "b").poked], [1, 0]);
});

test("three of the sequencer studio's boxes with pop and clear hidden on each: the load check says nothing of their views", async () => {
  const studio = (p) => fileURLToPath(new URL(`../../../../examples/gallery/sequencer-studio/${p}`, import.meta.url));
  const names = ["bells", "drums", "extra"];
  const glue = `import { workbench, page } from "kit/workbench";
import { bounce } from "bounce";
export default () => {
  ${names.map((n) => `const ${n} = bounce("${n}").param("gravity", { value: 90, min: 0, max: 250 }).param("bounce", { value: 1, min: 0.6, max: 1 }).ball("one", { kind: "circle", at: [20, 20], vel: [22, 0], size: 4, pitch: 72 });`).join("\n  ")}
  return workbench("three")${names.map((n) => `.part(${n})`).join("")}
    ${names.map((n) => `.wire(page.out.kick, ${n}.in.kick).hide(${n}.in.pop).hide(${n}.in.clear)`).join("\n    ")}
    .show({ dir: "row", items: [${names.map((n) => `{ share: 1, cell: ${n}.view.box }, { share: 1, cell: ${n}.view.deck }`).join(", ")}] });
};`;
  const b = await session({ bounce: readPackageDir(studio("bounce")) }, glue);
  assert.deepEqual(b.loaded.diagnostics.filter((d) => /^[WS]\d/.test(d.code)).map((d) => `${d.code} ${d.message}`), []);
});

test("the views fixture: a view of a part whose UI declares no Controls is refused, naming that it declares none", async () => {
  const b = await session({ dots: readPackageDir(dir("dots")), badge: readPackageDir(dir("badge")) }, readFileSync(dir("workbench.js"), "utf8"));
  const no = b.session.viewEvent("note", "wb-control", { control: "poke", value: { value: 1 } });
  assert.deepEqual(no.map((d) => d.code), ["N013"]);
  assert.match(no[0].message, /part note/);
  assert.match(no[0].message, /none/);
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 } }), []);
});

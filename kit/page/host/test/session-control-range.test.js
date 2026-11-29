// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// A Control's record against its declared range, on every path a record takes to the log (issue lLKfZP, from
// reviewer-view-97's probe P8): a view's wb-control, a custom element stage's, the generated form's and a device's
// (both session.control), and run.input. A number outside min and max and a text over max code points are N012,
// refused and never clamped; a boundary value is taken. And a wb-control whose phase is not one is N012, as wb-grip's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../load.js";
import { createSession } from "../session.js";
import { RunError } from "../../../run/index.js";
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
  const commits = [];
  const s = createSession(loaded, { context: fakeContext(), requestFrame: f.requestFrame, onCommit: (c) => commits.push(c) });
  s.start(); f.tick(0); f.tick(16);
  return { session: s, f, commits, log: (kind) => s.page.run.log.inputs.filter((e) => e.kind === kind), run: () => { f.tick(100); f.tick(300); } };
}
/** The views fixture: `poke` is a number Control, 0 to 10, wired to plot. */
const views = () => session({ dots: readPackageDir(dir("dots")), badge: readPackageDir(dir("badge")) }, readFileSync(dir("workbench.js"), "utf8"));
const duo = async (wires) => session({ voice: await voicePackage() }, duoGlue(wires));
const codes = (r) => r.map((d) => d.code);

test("a view's wb-control outside the Control's declared range is N012: not logged, not clamped (the probe's 99 into 0..10)", async () => {
  const b = await views();
  for (const value of [99, 10.001, -0.001, -5]) {
    const r = b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value } });
    assert.deepEqual(codes(r), ["N012"], String(value));
    assert.match(r[0].message, /poke/);
    assert.match(r[0].message, /min 0, max 10/);
  }
  assert.deepEqual(codes(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 99 }, phase: "preview" })), ["N012"], "a preview's record is a record");
  b.run();
  assert.deepEqual(b.log("control"), []);
  assert.equal(b.session.page.run.state("plot").poked, 0);
});

test("a view's wb-control inside the range is taken: exactly min, exactly max, and between", async () => {
  const b = await views();
  for (const value of [0, 10, 2.5]) assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value } }), [], String(value));
  assert.deepEqual(b.log("control").map((e) => e.value.value), [0, 10, 2.5], "logged as sent");
});

test("the same check on a stage's wb-control, the form's and a device's path (session.control), and run.input", async () => {
  const b = await views();
  assert.deepEqual(codes(b.session.element("wb-control", { control: "poke", value: { value: 99 } })), ["N012"], "a custom element stage");
  assert.deepEqual(codes(b.session.control("poke", { value: 99 })), ["N012"], "the generated form and the device adapters");
  assert.deepEqual(codes(b.session.control("poke", { value: 99 }, { timeStamp: 30, phase: "preview" })), ["N012"]);
  assert.throws(() => b.session.page.run.input({ kind: "control", part: "page", name: "poke", value: { value: 99 } }), (e) => e instanceof RunError && e.diagnostics[0].code === "N012");
  assert.throws(() => b.session.page.run.inputNow({ kind: "control", part: "page", name: "poke", value: { value: -1 } }), (e) => e instanceof RunError && e.diagnostics[0].code === "N012");
  assert.deepEqual(b.log("control"), []);
  // and each takes the boundary
  assert.deepEqual(b.session.element("wb-control", { control: "poke", value: { value: 10 } }), []);
  assert.deepEqual(b.session.control("poke", { value: 0 }), []);
  b.session.page.run.input({ kind: "control", part: "page", name: "poke", value: { value: 10 } });
  assert.equal(b.log("control").length, 3);
});

test("a wb-control whose phase is not one is N012 and logs nothing, from a view and from a stage; preview, commit and none are taken", async () => {
  const b = await views();
  for (const phase of ["nope", "cancel", "", null, 1, {}]) {
    const r = b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 }, phase });
    assert.deepEqual(codes(r), ["N012"], JSON.stringify(phase));
    assert.match(r[0].message, /"preview"/);
    assert.deepEqual(codes(b.session.element("wb-control", { control: "poke", value: { value: 1 }, phase })), ["N012"], `stage ${JSON.stringify(phase)}`);
  }
  assert.deepEqual(b.log("control"), []);
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 }, phase: "preview" }), []);
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 }, phase: "commit" }), []);
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 } }), []);
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 }, phase: undefined }), []);
  assert.equal(b.log("control").length, 4);
});

test("a text Control's max holds in code points on the way in: four characters of six UTF-16 units fit max 4, five do not", async () => {
  const b = await duo([".wire(page.out.tag, a.in.tag)"]);
  const four = "a😀é𝄞";
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "tag", value: { value: four } }), []);
  b.run();
  assert.equal(b.session.page.run.state("a").tag, four);
  const r = b.session.viewEvent("a", "wb-control", { control: "tag", value: { value: "abcde" } });
  assert.deepEqual(codes(r), ["N012"]);
  assert.match(r[0].message, /5 characters/);
  assert.deepEqual(codes(b.session.control("tag", { value: "😀😀😀😀😀" })), ["N012"], "the form's path");
  assert.deepEqual(b.session.control("tag", { value: "" }), []);
  b.run();
  assert.equal(b.session.page.run.state("a").tag, "");
});

test("a part's own knob (a Control with to, never a page input) is held to its declared range too", async () => {
  const b = await duo();
  const r = b.session.viewEvent("a", "wb-control", { control: "cutoff", value: { value: 99999 } });
  assert.deepEqual(codes(r), ["N012"]);
  assert.match(r[0].message, /min 20, max 2000/);
  assert.deepEqual(codes(b.session.control("a.cutoff", { value: 19 }, { phase: "preview" })), ["N012"], "the form's path, a preview");
  assert.equal(b.session.page.run.params("a").cutoff, 440);
  assert.deepEqual(b.commits, []);
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "cutoff", value: { value: 2000 } }), [], "exactly max");
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "cutoff", value: { value: 20 } }), [], "exactly min");
  assert.deepEqual(b.commits.map((c) => c.value), [2000, 20]);
});

test("odd wb-control details are refused and never throw (the probe's list)", async () => {
  const b = await views();
  for (const d of [null, undefined, 3, "x", [], { control: {}, value: {} }, { control: "poke" }, { control: "poke", value: { value: NaN } }, { control: "poke", value: {} }, { control: "poke", value: [] }, { control: "poke", value: { value: 1, extra: 2 } }]) {
    let r;
    assert.doesNotThrow(() => { r = b.session.viewEvent("plot", "wb-control", d); }, JSON.stringify(d));
    assert.ok(r.length === 1 && ["N012", "N013"].includes(r[0].code), JSON.stringify([d, r]));
  }
  assert.deepEqual(b.log("control"), []);
});

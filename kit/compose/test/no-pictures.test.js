// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// A glue composes no picture (the view-is-the-web deletion, leaf 62chBm): the stacking part is not exported, `.show`
// takes one thing, and the composed record holds no picture field. Several parts' pictures become one as stacked
// views, which each refusal's fix says and which is built here beside it. The parts are a lens bench and a synth,
// neither a founding example.

import { test } from "node:test";
import assert from "node:assert/strict";
import * as kit from "../index.js";
import { compose, stack, stackPlan, COMPOSE_CODES, LAYOUT_CODES } from "../index.js";
import { defineUI } from "../../define/index.js";
import { lens, synth } from "../../define/fixtures/controls-dialects.js";

const errors = (ds) => ds.filter((d) => d.severity === "error");

/** A bench `b` and a synth `fm`, each with a view in its own px frame, the frames joined. */
function parts() {
  const L = lens(), S = synth();
  const b = L("b").surface({ radius: 10, gap: 1 });
  const fm = S("fm");
  const packages = [
    { name: "lens", ui: defineUI(L, { views: { bench: { element: "lens-bench", module: "./bench.js", frame: "px" } } }) },
    { name: "synth", ui: defineUI(S, { views: { face: { element: "synth-face", module: "./face.js", frame: "px" } } }) },
  ];
  const bare = () => compose("no-pictures").part(b).part(fm);
  const c = () => bare().frame(fm.frame.px, b.frame.px, { scale: 0.25, offset: [10, 20] });
  return { b, fm, c, bare, options: { packages } };
}

test("kit/compose exports no stacking part: its surface is compose, the layout words, the page, the plan and the queue sizes", () => {
  assert.deepEqual(Object.keys(kit).sort(), [
    "ANCHORS", "CATCH_UP", "CLOCKS", "CLOCK_DEFAULT", "COMPOSE_CODES", "ComposeError", "GLUE_SPECIFIERS", "LAYOUT_CODES", "MIN_FRAME", "NOMINAL_FRAME", "PAGE",
    "callGlue", "catchUpOf", "compose", "formatDiagnostic", "isComposition", "page", "pageRuntimeFor", "planOf", "queueProblems", "reachOf", "replan", "rewriteGlue",
    "scanGlue", "split", "stack", "stackPlan", "stepsIn", "tabs", "viewAddress",
  ]);
});

test("a glue that imports the retired stacking part does not load: the module has no such export", async () => {
  const name = ["lay", "er"].join("");
  const glue = `import { compose, ${name} } from ${JSON.stringify(new URL("../index.js", import.meta.url).href)};\nexport default () => compose("g");`;
  await assert.rejects(import(`data:text/javascript;base64,${Buffer.from(glue).toString("base64")}`), /does not provide an export named/);
  // beside it: the same glue without the name loads
  const ok = await import(`data:text/javascript;base64,${Buffer.from(glue.replace(`, ${name}`, "")).toString("base64")}`);
  assert.equal(typeof ok.default, "function");
});

test(".show of two outputs is S102, and its fix says to stack views; the stack it names builds", () => {
  const { b, fm, c, options } = parts();
  const ds = errors(c().show(b.out.power, fm.out.power).check(options));
  assert.deepEqual(ds.map((d) => d.code), ["S102"]);
  assert.match(ds[0].message, /\.show\(b\.out\.power, fm\.out\.power\)/);
  assert.match(ds[0].message, /takes one thing/);
  assert.match(ds[0].fix, /\.show\(stack\(<part>\.view\.<view>, <part>\.view\.<view>\)\)/);
  // one output alone, and no argument, are S102 too, each naming its own call
  const one = errors(c().show(b.out.power).check(options));
  assert.deepEqual(one.map((d) => d.code), ["S102"]);
  assert.match(one[0].message, /\.show\(b\.out\.power\)/);
  assert.match(one[0].fix, /\.show\(b\)/);
  const none = errors(c().show().check(options));
  assert.deepEqual(none.map((d) => d.code), ["S102"]);
  assert.match(none[0].message, /\.show\(\)/);
  // beside it: what the fix says builds, and so does a part alone
  const stacked = c().show(stack(b.view.bench, fm.view.face)).build(options);
  assert.equal(stacked.layout.kind, "stack");
  assert.deepEqual(stacked.layout.items.map((v) => `${v.part}.${v.view}`), ["b.bench", "fm.face"]);
  assert.equal(c().show(fm).build(options).show, "fm");
});

test("the composed record holds its parts, wires, frames and layout, and no picture field; no code is about a picture", () => {
  const { b, fm, c, options } = parts();
  const rec = c().show(stack(b.view.bench, fm.view.face)).build(options);
  assert.deepEqual(Object.keys(rec), ["name", "clock", "viewControls", "parts", "wires", "frames", "show", "layout"]);
  assert.deepEqual(rec.parts.map((p) => Object.keys(p)), [["name", "dialect", "record"], ["name", "dialect", "record"]]);
  assert.deepEqual(Object.keys(COMPOSE_CODES).filter((k) => k.startsWith("S4")), []);
  assert.deepEqual(Object.keys(LAYOUT_CODES), ["S405"]);
});

// The anchored edge's worked example in the README: a label 160 by 24 stacked on a chart 192 by 128, centered along
// its top, 4 down. Until this leaf the edge's only tests of a placed picture stood on the retired stacking part.
test("a view stacked by an anchored edge is placed from the two extents in force, follows a wider bottom view, and a stack with no path is offered the anchor first", () => {
  const { b, fm, bare, options } = parts();
  const rec = bare().frame(fm.frame.px, b.frame.px, { scale: 1, anchor: ["center", "min"], offset: [0, 4] }).show(stack(b.view.bench, fm.view.face)).build(options);
  const frames = { b: { frames: { px: { dims: 2 } }, extents: { px: { min: [0, 0], max: [192, 128] } }, edges: [] }, fm: { frames: { px: { dims: 2 } }, extents: { px: { min: [0, 0], max: [160, 24] } }, edges: [] } };
  const plan = stackPlan(rec, rec.layout, (part) => frames[part] ?? null);
  assert.deepEqual(plan.ok && plan.items[1], { left: 16 / 192, top: 4 / 128, width: 160 / 192, height: 24 / 128, flip: [false, false] });
  // four cells of 16 wider: the label is still centered, with no edit to the glue
  frames.b.extents.px = { min: [0, 0], max: [256, 128] };
  const wider = stackPlan(rec, rec.layout, (part) => frames[part] ?? null);
  assert.deepEqual(wider.ok && wider.items[1], { left: 48 / 256, top: 4 / 128, width: 160 / 256, height: 24 / 128, flip: [false, false] });
  // no .frame at all: S251, whose fix places the upper view at its own size before it offers to scale it
  const ds = errors(bare().show(stack(b.view.bench, fm.view.face)).check(options));
  assert.deepEqual(ds.map((d) => d.code), ["S251"]);
  assert.match(ds[0].fix, /^place it with an anchor: \.frame\(fm\.frame\.px, b\.frame\.px, \{ scale: 1, anchor: "min" \}\)/);
  assert.match(ds[0].fix, /"fit"/);
});

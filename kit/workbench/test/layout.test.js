// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// What the composed record holds of the page tree, and where stackPlan places a stack. The tree's refusals are
// tree.test.js's. The parts are a lens bench and a synth, and a chart with a label stacked on it.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { defineUI, defineDialect, split, tabs, stack } from "../../define/index.js";
import { lens, synth, synthGrammar, synthDecl } from "../../define/fixtures/controls-dialects.js";
import { tiny as runTiny } from "../../run/test/helpers.js";
import { composedOf, page, stackPlan, WORKBENCH_CODES } from "../index.js";
import { check, codes, errors, here, spokenInItsOwnWords, workbench } from "./helpers.js";

/**
 * A bench `b` with two views (one in its frame px, one with none) and a synth `fm` with a face in its own px, the
 * synth's frame placed on the bench's unless `edge` is false.
 */
function parts(o = {}) {
  const L = lens(), S = o.synthDialect ? synthGrammar(o.synthDialect) : synth();
  const b = L("b").surface({ radius: 10, gap: 1 });
  const fm = S("fm");
  defineUI(L, {
    views: { bench: { element: "lens-bench", module: "./bench.js", label: "Bench", frame: "px" }, perf: { element: "lens-perf", module: "./perf.js" } },
    ...(o.layout ? { layout: o.layout } : {}),
  });
  defineUI(S, { views: { face: { element: "synth-face", module: "./face.js", label: "Face", frame: "px" } } });
  const bare = () => workbench("layout-test").part(b).part(fm);
  const w = () => (o.edge === false ? bare() : bare().edge(fm.frame.px, b.frame.px, o.edge ?? { scale: 0.25, offset: [10, 20] }));
  return { b, fm, w, bare };
}
const record = (w) => composedOf(w.build()).composed;
const failed = (w) => codes(errors(check(w)));

const VIEW = {
  bench: { kind: "view", part: "b", view: "bench", element: "lens-bench", module: "./bench.js", label: "Bench", frame: "px" },
  perf: { kind: "view", part: "b", view: "perf", element: "lens-perf", module: "./perf.js", label: "perf", frame: null },
  face: { kind: "view", part: "fm", view: "face", element: "synth-face", module: "./face.js", label: "Face", frame: "px" },
};
const row = (...cells) => ({ dir: "row", items: cells.map((cell) => ({ share: 1, cell })) });

test("the record's layout is a tree of tabs, splits and stacks over the parts' views and the generated views", () => {
  const { b, fm, w } = parts();
  const wb = w().show({ dir: "row", items: [{ share: 2, cell: { stack: [b.view.bench, fm.view.face] } }, { share: 1, cell: { tabs: [b.view.perf, "controls"] } }] });
  assert.deepEqual(errors(check(wb)), []);
  const r = record(wb);
  assert.equal(r.show, null, "a tree shows views, not one part's stage");
  assert.deepEqual(r.layout, {
    kind: "split", direction: "row", fractions: [2, 1],
    items: [
      { kind: "stack", items: [{ ...VIEW.bench, hits: "marked" }, { ...VIEW.face, hits: "marked", from: "fm.px", to: "b.px" }] },
      { kind: "tabs", items: [VIEW.perf, { kind: "generated", name: "controls" }] },
    ],
  });
});

test("a view handle alone is a layout, and a view with no label is labeled by its name", () => {
  const { b, w } = parts();
  const wb = w().show(b.view.perf);
  assert.deepEqual(failed(wb), []);
  assert.deepEqual(record(wb).layout, VIEW.perf);
});

test("two views side by side need no edge, and two views of one part in one frame stack with none", () => {
  const p = parts({ edge: false });
  assert.deepEqual(failed(p.w().show(row(p.b.view.bench, p.fm.view.face))), []);
  const L = lens();
  const b = L("b").surface({ radius: 10, gap: 1 });
  defineUI(L, { views: { bench: { element: "lens-bench", module: "./bench.js", frame: "px" }, over: { element: "lens-over", module: "./over.js", frame: "px" } } });
  const wb = workbench("one-part").part(b).show({ stack: [b.view.bench, b.view.over] });
  assert.deepEqual(failed(wb), []);
  assert.equal(record(wb).layout.items[1].from, "b.px");
});

test("a stack with a frame that declares no extent is S256, and a stack whose bottom view has no frame is S405", () => {
  const bare = defineDialect({ ...synthDecl(), frames: { px: { dims: 2, note: "pixels" } } });
  const p = parts({ synthDialect: bare, edge: { scale: 1, offset: [0, 0] } });
  const ds = errors(check(p.w().show({ stack: [p.b.view.bench, p.fm.view.face] })));
  assert.deepEqual(codes(ds), ["S256"]);
  assert.match(ds[0].message, /fm\.view\.face/);
  const q = parts();
  assert.deepEqual(failed(q.w().show({ stack: [q.b.view.perf, q.fm.view.face] })), ["S405"]);
});

test("a view handle is not a port: wiring one is B004, and a view of a part not handed over is B003", () => {
  const { b, fm, w } = parts();
  const wired = errors(check(w().wire(b.view.bench, fm.in.level).show(b)));
  assert.equal(wired[0]?.code, "B004");
  assert.match(`${wired[0].message} ${wired[0].tip}`, /view/);
  const other = lens()("elsewhere");
  const p = parts();
  assert.deepEqual(failed(p.w().show({ tabs: [p.b.view.bench, other.view.bench] })), ["B003"]);
});

test("a part shown alone records its layout: its UI's own, or its views in tabs; a part with no views has none", () => {
  const plain = parts();
  const r = record(plain.w().show(plain.b));
  assert.equal(r.show, "b");
  assert.deepEqual(r.layout, { kind: "tabs", items: [VIEW.bench, VIEW.perf] });
  const own = parts({ layout: split("column", [3, 1], "bench", tabs("perf", "state")) });
  assert.deepEqual(record(own.w().show(own.b)).layout, {
    kind: "split", direction: "column", fractions: [3, 1],
    items: [VIEW.bench, { kind: "tabs", items: [VIEW.perf, { kind: "generated", name: "state" }] }],
  });
  const L = lens();
  const b = L("b").surface({ radius: 10, gap: 1 });
  defineUI(L, {});
  assert.equal("layout" in record(workbench("bare").part(b).show(b)), false);
});

const box = (w, h) => ({ frames: { px: { dims: 2 } }, extents: { px: { min: [0, 0], max: [w, h] } }, edges: [] });

test("stackPlan places each upper view in the bottom view's box, from the frame edge and the extents in force", () => {
  const p = parts();
  const r = record(p.w().show({ stack: [p.b.view.bench, p.fm.view.face] }));
  const frames = { b: box(320, 200), fm: box(320, 200) };
  const framesOf = (part) => frames[part] ?? null;
  const plan = stackPlan(r, r.layout, framesOf);
  assert.equal(plan.ok, true);
  // the face's 320 by 200, a quarter size, its corner at (10, 20) of the bench's 320 by 200
  assert.deepEqual(plan.box, { min: [0, 0], max: [320, 200] });
  assert.deepEqual(plan.items, [
    { left: 0, top: 0, width: 1, height: 1, flip: [false, false] },
    { left: 10 / 320, top: 20 / 200, width: 0.25, height: 0.25, flip: [false, false] },
  ]);
  // a rebuild that changes an extent moves the placement: the plan is made from the extents in force
  frames.b = box(640, 400);
  assert.deepEqual(stackPlan(r, r.layout, framesOf).items[1], { left: 10 / 640, top: 20 / 400, width: 0.125, height: 0.125, flip: [false, false] });
  // an extent that is gone is a problem, not a throw
  delete frames.fm.extents.px;
  const gone = stackPlan(r, r.layout, framesOf);
  assert.equal(gone.ok, false);
  assert.match(gone.message, /fm\.px/);
});

test("stackPlan: an edge that flips an axis mirrors the view on it, and its box is the mapped extent's", () => {
  const p = parts({ edge: { scale: [1, -1], offset: [0, 200] } });
  const r = record(p.w().show({ stack: [p.b.view.bench, p.fm.view.face] }));
  assert.deepEqual(stackPlan(r, r.layout, () => box(320, 200)).items[1], { left: 0, top: 0, width: 1, height: 1, flip: [false, true] });
});

test("a render view's leaf is mounted in the kit's shell element: its module is the render file, and its fit rides along", () => {
  const L = lens(), S = synth();
  const b = L("b").surface({ radius: 10, gap: 1 });
  const fm = S("fm");
  defineUI(L, { views: { bench: { element: "lens-bench", module: "./bench.js", label: "Bench", frame: "px" } } });
  defineUI(S, { views: { face: { render: "./face.js", label: "Face", frame: "px", fit: "width" } } });
  const wb = workbench("render-leaf").part(b).part(fm).show(row(b.view.bench, fm.view.face));
  assert.deepEqual(failed(wb), []);
  const r = record(wb);
  assert.deepEqual(r.layout.items[1], { kind: "view", part: "fm", view: "face", element: "wb-view", module: "./face.js", label: "Face", frame: "px", render: "./face.js", fit: "width" });
  assert.deepEqual(r.layout.items[0], VIEW.bench, "a custom element's leaf is as it was");
});

test("a part whose UI stacks its own views: the stack's placement comes from the part's own edges", () => {
  const extent = (w, h) => () => ({ min: [0, 0], max: [w, h] });
  const t = runTiny("chart", {
    state: { n: "f64" }, inputs: false, ports: { in: {}, out: {} },
    frames: { px: { dims: 2, note: "p", extent: extent(64, 32) }, mark: { dims: 2, note: "m", extent: extent(8, 8) } },
    edges: () => [{ from: "mark", to: "px", scale: 2, offset: [4, 4] }],
  }, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), step: (s) => s });
  defineUI(t.grammar, { views: { plot: { element: "chart-plot", module: "./plot.js", frame: "px" }, cursor: { element: "chart-cursor", module: "./cursor.js", frame: "mark" } }, layout: stack("plot", "cursor") });
  const c = t.grammar("c");
  const r = record(workbench("chart").part(c).show(c));
  assert.equal(r.layout.kind, "stack");
  assert.equal(r.layout.items[1].from, "c.mark");
  assert.equal(r.layout.items[1].to, "c.px");
});

// ---- a label stacked on a chart ----

/**
 * A chart 192 by 128 with a value output `cursor`, a point in its pixels, and a label 160 by 24 that takes the cursor
 * as a point in its own; each declares one view in its frame.
 */
function chartAndLabel() {
  const chart = runTiny("chart", { state: { x: "f64" }, inputs: false, frames: { px: { dims: 2, note: "pixels", extent: (r) => ({ min: [0, 0], max: [r.size ?? 192, 128] }) } },
    ports: { out: { cursor: { seam: "point2@px", from: (s) => [s.x, 64] }, span: { seam: "f64@px", from: "x" } } } },
  { clock: () => ({ tick: 1 / 4 }), init: () => ({ x: 0 }), step: (s) => ({ x: s.x + 1 }) });
  const label = runTiny("label", { state: { at: "v2", span: "f64" }, frames: { px: { dims: 2, note: "pixels", extent: () => ({ min: [0, 0], max: [160, 24] }) } },
    ports: { in: { at: { seam: "point2@px", default: [0, 0] }, span: { seam: "f64@px", default: 0 } } } },
  { clock: () => ({ tick: 1 / 4 }), init: () => ({ at: [0, 0], span: 0 }), step: (s, c) => ({ at: c.inputs.at, span: c.inputs.span }) });
  defineUI(chart.grammar, { views: { plot: { element: "chart-plot", module: "./plot.js", frame: "px" } } });
  defineUI(label.grammar, { views: { caption: { element: "label-text", module: "./text.js", frame: "px" } } });
  const c = chart.grammar("plot"), l = label.grammar("title");
  const bare = () => workbench("titled-chart").part(c).part(l);
  // the label centered along the chart's top, 4 down, at its own size
  const titled = () => bare().edge(l.frame.px, c.frame.px, { scale: 1, anchor: ["center", "min"], offset: [0, 4] }).wire(c.out.cursor, l.in.at).wire(c.out.span, l.in.span);
  return { c, l, bare, titled };
}

test("a label stacked on a chart by an anchored edge, with a point and a quantity wired back along the same edge: one frame graph places the view and converts the wire", () => {
  const { c, l, titled } = chartAndLabel();
  const wb = titled().show({ stack: [c.view.plot, l.view.caption] });
  assert.deepEqual(errors(check(wb)), []);
  const r = record(wb);
  assert.deepEqual(Object.keys(r), ["name", "clock", "viewControls", "parts", "wires", "frames", "show", "layout"]);
  assert.equal(r.show, null);
  assert.equal(r.layout.kind, "stack");
  // label px → chart px is ×1 +[16, 4]; the wire runs it backward
  assert.deepEqual(r.frames.map((f) => [f.from, f.to, f.edge]), [["title.px", "plot.px", { scale: [1, 1], offset: [16, 4] }]]);
  assert.deepEqual(r.wires.map((w) => [w.from, w.to, w.convert.map((x) => [x.field, x.kind, x.scale, x.offset])]), [
    ["plot.out.cursor", "title.in.at", [["", "point", [1, 1], [-16, -4]]]],
    ["plot.out.span", "title.in.span", [["", "quantity", [1], [0]]]],
  ]);
  const { plan } = composedOf(wb.build());
  assert.equal(plan.length, 2);
  assert.match(plan[0], /^plot\.out\.cursor → title\.in\.at: .*point, .*anchored at line \d+/);
  const frames = { plot: box(192, 128), title: box(160, 24) };
  const framesOf = (part) => frames[part] ?? null;
  assert.deepEqual(stackPlan(r, r.layout, framesOf).items[1], { left: 16 / 192, top: 4 / 128, width: 160 / 192, height: 24 / 128, flip: [false, false] });
  // four cells of 16 wider: the label is still centered, with no edit to the file
  frames.plot = box(256, 128);
  assert.deepEqual(stackPlan(r, r.layout, framesOf).items[1], { left: 48 / 256, top: 4 / 128, width: 160 / 256, height: 24 / 128, flip: [false, false] });
});

test("a stack still needs its frames joined: S251 offers the anchor first, and then \"fit\"", () => {
  const { c, l, bare } = chartAndLabel();
  const wb = bare().show({ stack: [c.view.plot, l.view.caption] });
  const ds = errors(check(wb));
  assert.deepEqual(codes(ds), ["S251"]);
  assert.match(ds[0].tip, /^place it with an anchor: \.edge\(title\.frame\.px, plot\.frame\.px, \{ scale: 1, anchor: "min" \}\)/);
  assert.match(ds[0].tip, /"fit"/);
});

test(".show takes one thing: two of anything is B004 at the call", () => {
  const { c, l, titled } = chartAndLabel();
  const w = titled();
  const line = here(); const x = w.show(c, l);
  const ds = errors(check(x));
  assert.equal(ds[0]?.code, "B004", codes(ds).join(" "));
  assert.equal(ds[0].loc.start.line, line);
});

test("a stacked picture is the composed record's alone: no field of it and no code names a picture", () => {
  const p = parts();
  const r = record(p.w().show({ stack: [p.b.view.bench, p.fm.view.face] }));
  assert.deepEqual(Object.keys(r), ["name", "clock", "viewControls", "parts", "wires", "frames", "show", "layout"]);
  assert.deepEqual(r.parts.map((q) => Object.keys(q)), [["name", "dialect", "record"], ["name", "dialect", "record"]]);
  assert.deepEqual(Object.keys(WORKBENCH_CODES).filter((k) => k.startsWith("S4")), ["S405"]);
});

test("parts named layer and pointer, a param named layer and a Control named pointer compose: no word the kit retired is refused as a name", () => {
  const voice = runTiny("voice", { state: { n: "f64" }, inputs: false, ports: { in: { pointer: { seam: "Event<{ value: f64 }>" } }, out: { layer: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 0 }), step: (s) => s, events: { in: { pointer: 8 } } });
  const drone = runTiny("layer", { state: { n: "f64" }, ports: { in: { pointer: { seam: "f64", default: 0 } } } }, { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 0 }), step: (s) => s });
  defineUI(voice.grammar, { controls: { pointer: { kind: "number", min: 0, max: 9, value: 0 } } });
  const a = voice.grammar("layer").param("layer", { value: 1 }), b = drone.grammar("pointer").param("pointer", { value: 2 });
  const wb = workbench("named").part(a).part(b).wire(page.out.pointer, a.in.pointer).wire(a.out.layer, b.in.pointer).wire(a.out.layer, b.param.pointer).show(a);
  assert.deepEqual(errors(check(wb)), []);
  const r = record(wb);
  assert.deepEqual(r.parts.map((p) => [p.name, p.dialect]), [["page", "page"], ["layer", "voice"], ["pointer", "layer"]]);
  assert.deepEqual(Object.keys(r.parts[0].controls), ["pointer"]);
  assert.deepEqual(r.wires.map((w) => `${w.from} → ${w.to}`), ["page.out.pointer → layer.in.pointer", "layer.out.layer → pointer.in.pointer", "layer.out.layer → pointer.param.pointer"]);
  assert.equal(r.show, "layer");
});

after(spokenInItsOwnWords);

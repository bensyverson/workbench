// A glue's layout (project/2026-11-29-view-contract-draft.md, "Layout"; leaf hGVLvu): `.show(<layout>)` over the parts'
// `.view.<view>` handles and the generated views' names, with `tabs`, `split` and `stack`. A stack's box is its bottom
// view's frame, and every other view's frame must join it through the frame graph (S251, as a layer's input). The
// parts are a lens bench and a synth, neither a founding example.

import { test } from "node:test";
import assert from "node:assert/strict";
import { compose, tabs, split, stack, stackPlan, LAYOUT_CODES, COMPOSE_CODES } from "../index.js";
import { defineUI, defineDialect } from "../../define/index.js";
import { lens, synth, synthGrammar, synthDecl } from "../../define/fixtures/controls-dialects.js";

/** @param {any[]} ds */
const codes = (ds) => ds.filter((d) => d.severity === "error").map((d) => d.code);

/**
 * A bench `b` with two views (one in its frame px, one with none) and a synth `fm` with a face in its own px.
 * @param {{ frame?: unknown, face?: Record<string, unknown>, benchLayout?: unknown, synthDialect?: any }} [o]
 */
function kit(o = {}) {
  const L = lens(), S = o.synthDialect ? synthGrammar(o.synthDialect) : synth();
  const b = /** @type {any} */ (L("b")).surface({ radius: 10, gap: 1 });
  const fm = /** @type {any} */ (S("fm"));
  const benchUI = defineUI(L, /** @type {any} */ ({
    views: { bench: { element: "lens-bench", module: "./bench.js", label: "Bench", frame: "px" }, perf: { element: "lens-perf", module: "./perf.js" } },
    ...(o.benchLayout ? { layout: o.benchLayout } : {}),
  }));
  const synthUI = defineUI(S, /** @type {any} */ ({ views: { face: { element: "synth-face", module: "./face.js", label: "Face", frame: "px", ...o.face } } }));
  const packages = [{ name: "lens", ui: benchUI }, { name: "synth", ui: synthUI }];
  const c = compose("layout-test").part(b).part(fm);
  if (o.frame !== false) c.frame(fm.frame.px, b.frame.px, o.frame ?? { scale: 0.25, offset: [10, 20] });
  return { b, fm, c, packages, options: { packages } };
}

const VIEW = {
  bench: { kind: "view", part: "b", view: "bench", element: "lens-bench", module: "./bench.js", label: "Bench", frame: "px" },
  perf: { kind: "view", part: "b", view: "perf", element: "lens-perf", module: "./perf.js", label: "perf", frame: null },
  face: { kind: "view", part: "fm", view: "face", element: "synth-face", module: "./face.js", label: "Face", frame: "px" },
};

test("the layout codes are their own table, beside COMPOSE_CODES", () => {
  assert.deepEqual(Object.keys(LAYOUT_CODES), ["S405"]);
  assert.ok(!Object.hasOwn(COMPOSE_CODES, "S405"));
});

test(".show(<layout>) records a tree of tabs, splits and stacks over the parts' views and the generated views", () => {
  const { b, fm, c, options } = kit();
  c.show(split("row", [2, 1], stack(b.view.bench, fm.view.face), tabs(b.view.perf, "controls")));
  assert.deepEqual(c.check(options).filter((d) => d.severity === "error"), []);
  const rec = /** @type {any} */ (c.build(options));
  assert.equal(rec.show, null, "a layout shows views, not one part's stage");
  assert.deepEqual(rec.layout, {
    kind: "split", direction: "row", fractions: [2, 1],
    items: [
      { kind: "stack", items: [VIEW.bench, { ...VIEW.face, from: "fm.px", to: "b.px" }] },
      { kind: "tabs", items: [VIEW.perf, { kind: "generated", name: "controls" }] },
    ],
  });
});

test("a view handle alone is a layout, and a view with no label is labeled by its name", () => {
  const { b, c, options } = kit();
  c.show(b.view.perf);
  assert.deepEqual(codes(c.check(options)), []);
  assert.deepEqual(/** @type {any} */ (c.build(options)).layout, VIEW.perf);
});

test("a stack whose frames no frame path joins is S251, naming both views and the .frame that would join them", () => {
  const { b, fm, c, options } = kit({ frame: false });
  c.show(stack(b.view.bench, fm.view.face));
  const ds = c.check(options).filter((d) => d.severity === "error");
  assert.deepEqual(ds.map((d) => d.code), ["S251"]);
  assert.match(ds[0].message, /fm\.view\.face/);
  assert.match(ds[0].message, /b\.view\.bench/);
  assert.match(ds[0].message, /synth\.px/);
  assert.match(ds[0].message, /lens\.px/);
  assert.match(ds[0].fix, /\.frame\(fm\.frame\.px, b\.frame\.px/);
  assert.throws(() => c.build(options), /S251/);
  // what must still work: the same stack once the glue relates the frames, and the same two views side by side without
  const joined = kit();
  assert.deepEqual(codes(joined.c.show(stack(joined.b.view.bench, joined.fm.view.face)).check(joined.options)), []);
  const beside = kit({ frame: false });
  assert.deepEqual(codes(beside.c.show(split("row", [1, 1], beside.b.view.bench, beside.fm.view.face)).check(beside.options)), []);
});

test("two views of one part in one frame stack with no edge; a frame with no extent is S256", () => {
  const L = lens();
  const b = /** @type {any} */ (L("b")).surface({ radius: 10, gap: 1 });
  const ui = defineUI(L, /** @type {any} */ ({ views: { bench: { element: "lens-bench", module: "./bench.js", frame: "px" }, over: { element: "lens-over", module: "./over.js", frame: "px" } } }));
  const c = compose("one-part").part(b).show(stack(b.view.bench, b.view.over));
  assert.deepEqual(codes(c.check({ packages: [{ name: "lens", ui }] })), []);
  assert.equal(/** @type {any} */ (c.build({ packages: [{ name: "lens", ui }] })).layout.items[1].from, "b.px");
  // a synth whose frame declares no extent: the stack has no box to place it in
  const bare = defineDialect(/** @type {any} */ ({ ...synthDecl(), frames: { px: { dims: 2, note: "pixels" } } }));
  const k = kit({ synthDialect: bare, frame: { scale: 1, offset: [0, 0] } });
  k.c.show(stack(k.b.view.bench, k.fm.view.face));
  const ds = k.c.check(k.options).filter((d) => d.severity === "error");
  assert.deepEqual(ds.map((d) => d.code), ["S256"]);
  assert.match(ds[0].message, /fm\.view\.face/);
});

test("a view handle is not a port: wiring one is S102, saying a layout places it", () => {
  const { b, fm, c, options } = kit();
  const ds = c.wire(b.view.bench, fm.in.level).check(options).filter((d) => d.severity === "error");
  assert.deepEqual(ds.map((d) => d.code), ["S102"]);
  assert.match(ds[0].message, /b\.view\.bench is a view/);
});

test("a view the part's UI lacks is S111 with what it has; a part not in the composition is S102", () => {
  const { b, fm, c, options } = kit();
  const ds = c.show(tabs(b.view.bnch, fm.view.face)).check(options).filter((d) => d.severity === "error");
  assert.deepEqual(ds.map((d) => d.code), ["S111"]);
  assert.match(ds[0].message, /part 'b' \(lens\) has no view 'bnch'\. Did you mean 'bench'\? Its views: bench, perf/);
  // without the packages the kit cannot know a part's views, and says so
  const blind = kit();
  const none = blind.c.show(blind.b.view.bench).check({}).filter((d) => d.severity === "error");
  assert.deepEqual(none.map((d) => d.code), ["S111"]);
  assert.match(none[0].fix, /packages/);
  const other = /** @type {any} */ (lens()("elsewhere"));
  const out = kit();
  assert.deepEqual(codes(out.c.show(tabs(out.b.view.bench, other.view.bench)).check(out.options)), ["S102"]);
});

test("each malformed layout is S405", () => {
  /** @type {Array<[string, (k: ReturnType<typeof kit>) => unknown]>} */
  const cases = [
    ["a name that is no generated view", (k) => tabs(k.b.view.bench, "sidebar")],
    ["a handle that is not a view's", (k) => tabs(k.b.view.bench, k.b.out.view)],
    ["empty tabs", () => tabs()],
    ["a split's fractions", (k) => split("row", [1], k.b.view.bench, k.fm.view.face)],
    ["a stack of one", (k) => stack(k.b.view.bench)],
    ["a stack holding a generated view", (k) => stack(k.b.view.bench, "controls")],
    ["a stacked view with no frame", (k) => stack(k.b.view.bench, k.b.view.perf)],
    ["a stack whose bottom view has no frame", (k) => stack(k.b.view.perf, k.fm.view.face)],
    ["a view placed twice", (k) => tabs(k.b.view.bench, k.b.view.bench)],
    ["a generated view placed twice", () => tabs("controls", "controls")],
  ];
  for (const [label, make] of cases) {
    const k = kit();
    assert.deepEqual(codes(k.c.show(make(k)).check(k.options)), ["S405"], label);
  }
  const k = kit();
  const d = k.c.show(tabs(k.b.view.bench, "sidebar")).check(k.options).find((x) => x.code === "S405");
  assert.match(String(d?.fix), /editor, diagnostics, controls, params, readouts, traces, state, text/);
});

test(".show(<part>) of a part whose UI declares views records its layout: the UI's own, or its views in tabs", () => {
  const plain = kit();
  plain.c.show(plain.b);
  const rec = /** @type {any} */ (plain.c.build(plain.options));
  assert.equal(rec.show, "b");
  assert.deepEqual(rec.layout, { kind: "tabs", items: [VIEW.bench, VIEW.perf] });
  const own = kit({ benchLayout: split("column", [3, 1], "bench", tabs("perf", "state")) });
  own.c.show(own.b);
  assert.deepEqual(/** @type {any} */ (own.c.build(own.options)).layout, {
    kind: "split", direction: "column", fractions: [3, 1],
    items: [VIEW.bench, { kind: "tabs", items: [VIEW.perf, { kind: "generated", name: "state" }] }],
  });
  // a part with no views has no layout, as before
  const L = lens();
  const b = /** @type {any} */ (L("b")).surface({ radius: 10, gap: 1 });
  const bare = compose("bare").part(b).show(b).build({ packages: [{ name: "lens", ui: defineUI(L, { stage: { draw: "view" } }) }] });
  assert.equal("layout" in bare, false);
});

test("the page shows one thing: a second .show, a layout after a part or a part after a layout, is S102", () => {
  const k = kit();
  assert.deepEqual(codes(k.c.show(k.b.view.bench).show(k.b).check(k.options)), ["S102"]);
  const j = kit();
  assert.deepEqual(codes(j.c.show(j.b).show(tabs(j.b.view.bench)).check(j.options)), ["S102"]);
});

test("stackPlan places each upper view in the bottom view's box, from the frame edge and the extents in force", () => {
  const { b, fm, c, options } = kit();
  c.show(stack(b.view.bench, fm.view.face));
  const rec = /** @type {any} */ (c.build(options));
  /** @type {Record<string, any>} */
  const frames = { b: { frames: { px: { dims: 2 } }, extents: { px: { min: [0, 0], max: [320, 200] } }, edges: [] }, fm: { frames: { px: { dims: 2 } }, extents: { px: { min: [0, 0], max: [320, 200] } }, edges: [] } };
  const plan = stackPlan(rec, rec.layout, (part) => frames[part] ?? null);
  assert.equal(plan.ok, true);
  // the face's 320 by 200, a quarter size, its corner at (10, 20) of the bench's 320 by 200
  assert.deepEqual(plan.ok && plan.box, { min: [0, 0], max: [320, 200] });
  assert.deepEqual(plan.ok && plan.items, [
    { left: 0, top: 0, width: 1, height: 1, flip: [false, false] },
    { left: 10 / 320, top: 20 / 200, width: 0.25, height: 0.25, flip: [false, false] },
  ]);
  // a rebuild that changes an extent moves the placement: the plan is made from the extents in force
  frames.b.extents.px = { min: [0, 0], max: [640, 400] };
  const wider = stackPlan(rec, rec.layout, (part) => frames[part] ?? null);
  assert.deepEqual(wider.ok && wider.items[1], { left: 10 / 640, top: 20 / 400, width: 0.125, height: 0.125, flip: [false, false] });
  // an extent that is gone is a problem, not a throw
  delete frames.fm.extents.px;
  const gone = stackPlan(rec, rec.layout, (part) => frames[part] ?? null);
  assert.equal(gone.ok, false);
  assert.match(String(!gone.ok && gone.message), /fm\.px/);
});

test("stackPlan: an edge that flips an axis mirrors the view on it, and its box is the mapped extent's", () => {
  const { b, fm, c, options } = kit({ frame: { scale: [1, -1], offset: [0, 200] } });
  c.show(stack(b.view.bench, fm.view.face));
  const rec = /** @type {any} */ (c.build(options));
  const box = { min: [0, 0], max: [320, 200] };
  const plan = stackPlan(rec, rec.layout, () => ({ frames: { px: { dims: 2 } }, extents: { px: box }, edges: [] }));
  assert.deepEqual(plan.ok && plan.items[1], { left: 0, top: 0, width: 1, height: 1, flip: [false, true] });
});

test("a render view's leaf is mounted in the kit's shell element: its module is the render file, and its fit rides along", () => {
  // leaf X7ckxu: a view declares render in place of element and module (kit/view); the host mounts every leaf the same way
  const L = lens(), S = synth();
  const b = /** @type {any} */ (L("b")).surface({ radius: 10, gap: 1 });
  const fm = /** @type {any} */ (S("fm"));
  const packages = [
    { name: "lens", ui: defineUI(L, /** @type {any} */ ({ views: { bench: { element: "lens-bench", module: "./bench.js", label: "Bench", frame: "px" } } })) },
    { name: "synth", ui: defineUI(S, /** @type {any} */ ({ views: { face: { render: "./face.js", label: "Face", frame: "px", fit: "width" } } })) },
  ];
  const c = compose("render-leaf").part(b).part(fm).show(split("row", [1, 1], b.view.bench, fm.view.face));
  assert.deepEqual(c.check({ packages }).filter((d) => d.severity === "error"), []);
  const rec = /** @type {any} */ (c.build({ packages }));
  assert.deepEqual(rec.layout.items[1], { kind: "view", part: "fm", view: "face", element: "wb-view", module: "./face.js", label: "Face", frame: "px", render: "./face.js", fit: "width" });
  assert.deepEqual(rec.layout.items[0], VIEW.bench, "a custom element's leaf is as it was");
});

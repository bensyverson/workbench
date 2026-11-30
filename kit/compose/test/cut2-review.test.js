// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The review of the second cut of the view-is-the-web deletion (commit 932a60a, leaf 62chBm): probes of what the cut
// must not have changed in a composition that never held a picture, and of each refusal in both directions. All hold
// kept behavior (the review found nothing to file in kit/compose). The parts are a chart with a label stacked on it
// and a cursor point wired between them, and two parts named with the retired words; none is a founding example.

import { test } from "node:test";
import assert from "node:assert/strict";
import { compose, stack, tabs, split, stackPlan, page, COMPOSE_CODES } from "../index.js";
import { defineUI } from "../../define/index.js";
import { tiny, controlsOf } from "../../run/test/helpers.js";

const errors = (ds) => ds.filter((d) => d.severity === "error");

/**
 * A chart 192 by 128 (its extent follows `size`, the width) with a value output `cursor`, a point in its pixels, and
 * a label 160 by 24 that takes the cursor as a point in its own; each declares one view in its frame.
 */
function chartAndLabel() {
  const chart = tiny("chart", { state: { x: "f64" }, inputs: false, frames: { px: { dims: 2, note: "pixels", extent: (r) => ({ min: [0, 0], max: [r.size ?? 192, 128] }) } },
    ports: { out: { cursor: { seam: "point2@px", from: (s) => [s.x, 64] }, span: { seam: "f64@px", from: "x" } } } },
  { clock: () => ({ tick: 1 / 4 }), init: () => ({ x: 0 }), step: (s) => ({ x: s.x + 1 }) });
  const label = tiny("label", { state: { at: "v2", span: "f64" }, frames: { px: { dims: 2, note: "pixels", extent: () => ({ min: [0, 0], max: [160, 24] }) } },
    ports: { in: { at: { seam: "point2@px", default: [0, 0] }, span: { seam: "f64@px", default: 0 } } } },
  { clock: () => ({ tick: 1 / 4 }), init: () => ({ at: [0, 0], span: 0 }), step: (s, c) => ({ at: c.inputs.at, span: c.inputs.span }) });
  const c = chart.grammar("plot"), l = label.grammar("title");
  const packages = [
    { name: "chart", ui: defineUI(chart.grammar, { views: { plot: { element: "chart-plot", module: "./plot.js", frame: "px" } } }) },
    { name: "label", ui: defineUI(label.grammar, { views: { caption: { element: "label-text", module: "./text.js", frame: "px" } } }) },
  ];
  const options = { runtimes: [chart.runtime, label.runtime], packages };
  const bare = () => compose("titled-chart").part(c).part(l);
  // the label centered along the chart's top, 4 down, at its own size
  const glue = () => bare().frame(l.frame.px, c.frame.px, { scale: 1, anchor: ["center", "min"], offset: [0, 4] }).wire(c.out.cursor, l.in.at).wire(c.out.span, l.in.span);
  return { c, l, bare, glue, options };
}

test("a label stacked on a chart by an anchored edge, with a point and a quantity wired back along the same edge: one frame graph places the view and converts the wire", () => {
  const { c, l, glue, options } = chartAndLabel();
  const built = glue().show(stack(c.view.plot, l.view.caption));
  assert.deepEqual(errors(built.check(options)), []);
  const rec = built.build(options);
  assert.deepEqual(Object.keys(rec), ["name", "clock", "viewControls", "parts", "wires", "frames", "show", "layout"]);
  assert.equal(rec.show, null);
  assert.equal(rec.layout.kind, "stack");
  // label px → chart px is ×1 +[16, 4]; the wire runs it backward
  assert.deepEqual(rec.frames.map((f) => [f.from, f.to, f.edge]), [["title.px", "plot.px", { scale: [1, 1], offset: [16, 4] }]]);
  assert.deepEqual(rec.wires.map((w) => [w.from, w.to, w.convert.map((x) => [x.field, x.kind, x.scale, x.offset])]), [
    ["plot.out.cursor", "title.in.at", [["", "point", [1, 1], [-16, -4]]]],
    ["plot.out.span", "title.in.span", [["", "quantity", [1], [0]]]],
  ]);
  assert.equal(built.plan(options).length, 2);
  assert.match(built.plan(options)[0], /^plot\.out\.cursor → title\.in\.at: .*point, .*anchored at line \d+/);
  const frames = { plot: { frames: { px: { dims: 2 } }, extents: { px: { min: [0, 0], max: [192, 128] } }, edges: [] }, title: { frames: { px: { dims: 2 } }, extents: { px: { min: [0, 0], max: [160, 24] } }, edges: [] } };
  const plan = stackPlan(rec, rec.layout, (part) => frames[part] ?? null);
  assert.deepEqual(plan.ok && plan.items[1], { left: 16 / 192, top: 4 / 128, width: 160 / 192, height: 24 / 128, flip: [false, false] });
});

test(".show takes one thing: a part, a view, tabs, a split or a stack each build; two of anything, or nothing, is S102 with a fix, and none throws", () => {
  const { c, l, glue, options } = chartAndLabel();
  // what must still work
  assert.equal(glue().show(c).build(options).show, "plot");
  assert.equal(glue().show(l.view.caption).build(options).layout.kind, "view");
  assert.equal(glue().show(tabs(c.view.plot, l.view.caption)).build(options).layout.kind, "tabs");
  assert.equal(glue().show(split("row", [1, 1], c.view.plot, l.view.caption)).build(options).layout.kind, "split");
  assert.equal(glue().show(stack(c.view.plot, l.view.caption)).build(options).layout.kind, "stack");
  assert.equal(glue().build(options).show, null, "and a glue that shows nothing builds");
  // what is refused, by code, with the call as written and what to write
  const refused = [
    [glue().show(c, l), /\.show\(plot, title\).*takes one thing/, /stack/],
    [glue().show(c.view.plot, l.view.caption), /takes one thing/, /\.show\(stack\(<part>\.view\.<view>, <part>\.view\.<view>\)\)/],
    [glue().show(stack(c.view.plot, l.view.caption), c), /takes one thing/, /stack/],
    [glue().show(c.out.cursor, c.out.span), /\.show\(plot\.out\.cursor, plot\.out\.span\).*takes one thing/, /stack/],
    [glue().show(), /\.show\(\).*takes one thing/, /\.show\(<part>\)/],
    [glue().show(c.out.cursor), /\.show\(plot\.out\.cursor\): an output is not shown/, /\.show\(plot\)/],
    [glue().show(undefined), /show takes a part of the composition/, /\.part/],
    [glue().show(null), /show takes a part of the composition/, /\.part/],
    [glue().show("plot"), /./, /./],
    [glue().show(c).show(l), /after \.show\(plot\)/, /once/],
    [glue().show(c).show(stack(c.view.plot, l.view.caption)), /after \.show\(plot\)/, /once/],
  ];
  for (const [built, message, fix] of refused) {
    const ds = errors(built.check(options));
    assert.ok(ds.length >= 1 && ds.every((d) => /^S\d{3}$/.test(d.code)), JSON.stringify(ds.map((d) => d.code)));
    assert.match(ds[0].message, message);
    assert.match(ds[0].fix, fix);
    assert.ok(Object.hasOwn(COMPOSE_CODES, ds[0].code) || ds[0].code === "S405", `${ds[0].code} is a code the module lists`);
  }
  // each of the first six is S102 alone
  for (const [built] of refused.slice(0, 6)) assert.deepEqual(errors(built.check(options)).map((d) => d.code), ["S102"]);
});

test("parts named layer and pointer, a param named layer and a Control named pointer compose: the retired words are refused nowhere as names", () => {
  const voice = tiny("voice", { state: { n: "f64" }, inputs: false, ports: { in: { pointer: { seam: "Event<{ value: f64 }>" } }, out: { layer: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 0 }), step: (s) => s, events: { in: { pointer: 8 } } });
  const drone = tiny("layer", { state: { n: "f64" }, ports: { in: { pointer: { seam: "f64", default: 0 } } } }, { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 0 }), step: (s) => s });
  const a = voice.grammar("layer").param("layer", { value: 1 }), b = drone.grammar("pointer").param("pointer", { value: 2 });
  const packages = controlsOf(voice, { pointer: { kind: "number", min: 0, max: 9, value: 0 } });
  const built = compose("named").part(a).part(b).wire(page.out.pointer, a.in.pointer).wire(a.out.layer, b.in.pointer).wire(a.out.layer, b.param.pointer).show(a);
  assert.deepEqual(errors(built.check({ runtimes: [voice.runtime, drone.runtime], packages })), []);
  const rec = built.build({ runtimes: [voice.runtime, drone.runtime], packages });
  assert.deepEqual(rec.parts.map((p) => [p.name, p.dialect, Object.keys(p).sort()]), [["page", "page", ["controls", "dialect", "name", "record"]], ["layer", "voice", ["dialect", "name", "record"]], ["pointer", "layer", ["dialect", "name", "record"]]]);
  assert.deepEqual(Object.keys(rec.parts[0].controls), ["pointer"]);
  assert.deepEqual(rec.wires.map((w) => `${w.from} → ${w.to}`), ["page.out.pointer → layer.in.pointer", "layer.out.layer → pointer.in.pointer", "layer.out.layer → pointer.param.pointer"]);
  assert.equal(rec.show, "layer");
});

test("a stack still needs its frames joined, has its own refusals, and the wires' S251 offers no anchor first: the stack's fix is the stack's alone", () => {
  const { c, l, bare, options } = chartAndLabel();
  // a point wire with no frame path: fit, then the edge; an anchor first is for a stacked view
  const wired = errors(bare().wire(c.out.cursor, l.in.at).check(options));
  assert.deepEqual(wired.map((d) => d.code), ["S251"]);
  assert.match(wired[0].fix, /^write \.frame\(plot\.frame\.px, title\.frame\.px, "fit"\)/);
  const stacked = errors(bare().show(stack(c.view.plot, l.view.caption)).check(options));
  assert.deepEqual(stacked.map((d) => d.code), ["S251"]);
  assert.match(stacked[0].fix, /^place it with an anchor: \.frame\(title\.frame\.px, plot\.frame\.px, \{ scale: 1, anchor: "min" \}\)/);
  // a stack of one view, and one holding a generated view, are the layout's S405
  assert.deepEqual(errors(bare().show(stack(c.view.plot)).check(options)).map((d) => d.code), ["S405"]);
  assert.deepEqual(errors(bare().show(stack(c.view.plot, "editor")).check(options)).map((d) => d.code), ["S405"]);
});

test("a loop with no delay is S115, and its fix offers every hop: no hop is held back now that no part takes fixed wires", () => {
  const node = (n) => tiny(n, { state: { v: "f64" }, ports: { in: { v: { seam: "f64", default: 0 } }, out: { v: { seam: "f64", from: "v" } } } }, { clock: () => ({ tick: 1 / 4 }), init: () => ({ v: 0 }), step: (s) => s });
  const A = node("amp"), B = node("comp"), a = A.grammar("a"), b = B.grammar("b");
  const ds = errors(compose("loop").part(a).part(b).wire(a.out.v, b.in.v).wire(b.out.v, a.in.v).check());
  assert.deepEqual(ds.map((d) => d.code), ["S115"]);
  assert.match(ds[0].fix, /a → b: \.wire\(a\.out\.v, b\.in\.v, \{ delay: true \}\); or b → a: \.wire\(b\.out\.v, a\.in\.v, \{ delay: true \}\)/);
});

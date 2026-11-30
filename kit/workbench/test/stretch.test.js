// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The "stretch" edge: the first frame's extent onto the second's, a scale per axis. The fixtures are not games: a gauge
// band and a ruler over a chart of another aspect.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineUI } from "../../define/index.js";
import { composedOf, stackPlan, replan, formatDiagnostic } from "../index.js";
import { codes, check, one, tiny, port, out, workbench } from "./helpers.js";

/** A 2-D frame with this extent. */
const box = (min, max) => ({ dims: 2, note: "n", extent: () => ({ min, max }) });
/** The band's 100 × 1 onto the chart's 200 × 128: ×2 across, ×128 down. */
const BAND = box([0, 0], [100, 1]);
const PLOT = box([10, 20], [210, 148]);
const STRETCHED = { scale: [2, 128], offset: [10, 20] };

/** `a.frame.<fa>` related to `b.frame.<fb>` by `rel`, with `a.o` wired to `b.i`. */
function related(rel, o, i, fa = { band: BAND }, fb = { plot: PLOT }) {
  const a = tiny("gauge", { out: { o } }, fa)("a"), b = tiny("chart", { in: { i } }, fb)("b");
  return { a, b, w: () => workbench("t").part(a).part(b).edge(a.frame[Object.keys(fa)[0]], b.frame[Object.keys(fb)[0]], rel).wire(a.out.o, b.in.i).show(a) };
}

test('"stretch" maps each axis of the first extent onto the second\'s, where "fit" keeps one scale and centers', () => {
  const w = related("stretch", out("point2@band"), port("point2@plot")).w();
  assert.deepEqual(codes(check(w)), []);
  const { composed, plan } = composedOf(w.build());
  assert.deepEqual(composed.frames.map((f) => [f.given, f.edge]), [["stretch", STRETCHED]]);
  assert.deepEqual([composed.wires[0].convert[0].scale, composed.wires[0].convert[0].offset], [[2, 128], [10, 20]]);
  assert.match(plan.join("\n"), /\(stretch at line \d+: \[0, 0\]\.\.\[100, 1\] in \[10, 20\]\.\.\[210, 148\]\)/);
  const fitted = composedOf(related("fit", out("point2@band"), port("point2@plot")).w().build()).composed;
  assert.deepEqual(fitted.frames[0].edge, { scale: [2, 2], offset: [10, 83] });
});

test('"stretch" carries a vector by each axis\'s scale, and refuses a quantity across different aspects (S254)', () => {
  const vec = composedOf(related("stretch", out("vec2@band"), port("vec2@plot")).w().build()).composed;
  assert.deepEqual([vec.wires[0].convert[0].scale, vec.wires[0].convert[0].offset], [[2, 128], [0, 0]]);
  const quantity = check(related("stretch", out("f64@band"), port("f64@plot")).w());
  assert.deepEqual(codes(quantity), ["S254"]);
  assert.match(quantity[0].message, /stretch at line/);
  // of one aspect, the two scales are equal, and a length crosses
  const same = related("stretch", out("f64@band"), port("f64@plot"), { band: box([0, 0], [100, 50]) }, { plot: box([0, 0], [200, 100]) });
  assert.deepEqual(codes(check(same.w())), []);
});

test('"stretch" between 1-dim frames is the one scale', () => {
  const time = { dims: 1, note: "n", extent: () => ({ min: [0], max: [4] }) };
  const line = { dims: 1, note: "n", extent: () => ({ min: [10], max: [12] }) };
  const w = related("stretch", out("f64@t"), port("f64@x"), { t: time }, { x: line }).w();
  assert.deepEqual(codes(check(w)), []);
  assert.deepEqual(composedOf(w.build()).composed.frames[0].edge, { scale: [0.5], offset: [10] });
});

test('"stretch" is refused as "fit" is: S256 for different dims and for a frame with no extent, each named', () => {
  for (const word of ["fit", "stretch"]) {
    const solid = related(word, out("f64"), port("f64"), { band: BAND }, { solid: { dims: 3, note: "n", extent: () => ({ min: [0, 0, 0], max: [1, 1, 1] }) } });
    one(check(solid.w()),"S256", null, new RegExp(`"${word}"\\): gauge\\.band has 2 dims and chart\\.solid 3; ${word} maps one extent onto another of the same dims`));
    const bare = related(word, out("point2@band"), port("point2@plot"), { band: BAND }, { plot: { dims: 2, note: "n" } });
    one(check(bare.w()), "S256", null, new RegExp(`"${word}"\\): chart\\.plot declares no extent, so ${word} has no size to map`));
  }
});

test('"stretch" is refused as "fit" is for an extent that is flipped or has no width', () => {
  for (const [min, max] of [[[0, 1], [100, 0]], [[0, 0], [0, 1]]]) {
    const said = (word) => check(related(word, out("point2@band"), port("point2@plot"), { band: box(min, max) }).w()).map((d) => `${d.code} ${d.message.replaceAll(word, "<word>")}`);
    const fit = said("fit");
    assert.ok(fit.length > 0);
    assert.deepEqual(said("stretch"), fit);
  }
});

test('S251\'s and S257\'s fixes offer "stretch" beside "fit", and say what each does', () => {
  const a = tiny("gauge", { out: { o: out("point2@band") } }, { band: BAND })("a"), b = tiny("chart", { in: { i: port("point2@plot") } }, { plot: PLOT })("b");
  const apart = check(workbench("t").part(a).part(b).wire(a.out.o, b.in.i).show(a));
  one(apart, "S251", null, /\.edge\(a\.frame\.band, b\.frame\.plot, "fit"\)[^.]*one scale/, /\.edge\(a\.frame\.band, b\.frame\.plot, "stretch"\)[^.]*scale per axis/);
  const zero = check(workbench("t").part(a).part(b).edge(a.frame.band, b.frame.plot, { scale: 0 }).wire(a.out.o, b.in.i).show(a));
  one(zero, "S257", null, /\.edge\(a\.frame\.band, b\.frame\.plot, "fit"\)/, /\.edge\(a\.frame\.band, b\.frame\.plot, "stretch"\)/);
});

/** A chart, and a gauge band and a ruler whose views are stacked on it. */
function stacked() {
  const Chart = tiny("chart", {}, { plot: PLOT });
  const Band = tiny("band", {}, { band: BAND });
  const Ruler = tiny("ruler", {}, { marks: box([0, 0], [24, 600]) });
  defineUI(Chart, { views: { plot: { element: "chart-plot", module: "./plot.js", frame: "plot" } } });
  defineUI(Band, { views: { bar: { element: "band-bar", module: "./bar.js", frame: "band" } } });
  defineUI(Ruler, { views: { ruler: { element: "ruler-ruler", module: "./ruler.js", frame: "marks" } } });
  const chart = Chart("chart"), band = Band("band"), ruler = Ruler("ruler");
  return { chart, band, ruler, w: workbench("t").part(chart).part(band).part(ruler) };
}

test("a view stacked by \"stretch\" fills the box, whatever its aspect, and still does when an extent changes", () => {
  const p = stacked();
  const w = p.w.edge(p.band.frame.band, p.chart.frame.plot, "stretch").edge(p.ruler.frame.marks, p.chart.frame.plot, "stretch")
    .show({ stack: [p.chart.view.plot, p.band.view.bar, p.ruler.view.ruler] });
  assert.deepEqual(codes(check(w)), []);
  const { composed } = composedOf(w.build());
  const facts = (name, min, max) => ({ frames: { [name]: { dims: 2 } }, extents: { [name]: { min, max } }, edges: [] });
  const full = { left: 0, top: 0, width: 1, height: 1, flip: [false, false] };
  for (const frames of [
    { chart: facts("plot", [10, 20], [210, 148]), band: facts("band", [0, 0], [100, 1]), ruler: facts("marks", [0, 0], [24, 600]) },
    { chart: facts("plot", [0, 0], [640, 90]), band: facts("band", [-5, 0], [5, 3]), ruler: facts("marks", [0, 0], [24, 90]) },
  ]) {
    const plan = stackPlan(composed, composed.layout, (n) => frames[n]);
    assert.equal(plan.ok, true, plan.message);
    for (const item of plan.items) {
      for (const k of ["left", "top", "width", "height"]) assert.ok(Math.abs(item[k] - full[k]) < 1e-9, `${k}: ${JSON.stringify(item)}`);
      assert.deepEqual(item.flip, [false, false]);
    }
  }
  // a re-plan that finds an extent gone names the word that was written
  const gone = replan(composed, (n) => (n === "band" ? { frames: { band: { dims: 2 } }, extents: {}, edges: [] } : n === "chart" ? facts("plot", [0, 0], [1, 1]) : facts("marks", [0, 0], [1, 1])));
  assert.equal(gone.ok, false);
  assert.match(gone.diagnostics[0].message, /"stretch"\): band\.band now declares no extent/);
});

test('a stacked view with no frame path is S251, whose fix offers "stretch"', () => {
  const p = stacked();
  const ds = check(p.w.show({ stack: [p.chart.view.plot, p.band.view.bar] }));
  assert.deepEqual(codes(ds), ["S251"], ds.map((d) => formatDiagnostic(d)).join("\n"));
  assert.match(ds[0].tip, /\.edge\(band\.frame\.band, chart\.frame\.plot, "stretch"\)/);
});

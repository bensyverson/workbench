// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The page tree, `.show`'s one value: splits, tabs, stacks and a stacked view's `hits`. The fixtures are not games: a
// label over a chart, and a playhead over a piano roll.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, defineUI, siteOf, stack } from "../../define/index.js";
import { composedOf, stackPlan } from "../index.js";
import { codes, check, errors, here, one, tiny, port, out, workbench } from "./helpers.js";
import { both, split as oldSplit, tabs as oldTabs, stack as oldStack } from "./both.js";

const box = (w, h) => ({ dims: 2, note: "n", extent: () => ({ min: [0, 0], max: [w, h] }) });

/** A chart, and a label whose view says nothing of the pointer; a transport whose playhead takes every hit; a roll. */
function parts(more = {}) {
  const Chart = tiny("chart", { out: { o: out("f64") } }, { plot: box(192, 128) });
  const Label = tiny("label", {}, { text: box(160, 24) });
  const Head = tiny("head", {}, { beats: box(16, 1) });
  const Roll = tiny("roll", {}, { grid: box(16, 48), line: { dims: 1, note: "n", extent: () => ({ min: [0], max: [1] }) } });
  const uis = [
    defineUI(Chart, { views: { plot: { element: "chart-plot", module: "./plot.js", frame: "plot" }, key: { element: "chart-key", module: "./key.js" } } }),
    defineUI(Label, { views: { title: { element: "label-title", module: "./title.js", frame: "text" } } }),
    defineUI(Head, { views: { line: { element: "head-line", module: "./line.js", frame: "beats", ...(more.hits ? { hits: more.hits } : {}) } } }),
    defineUI(Roll, { views: { grid: { element: "roll-grid", module: "./grid.js", frame: "grid" }, bar: { element: "roll-bar", module: "./bar.js", frame: "line" } } }),
  ];
  return { chart: Chart("chart"), label: Label("label"), head: Head("head"), roll: Roll("roll"), uis };
}
const over = { scale: 1, anchor: "min" };
const start = (p) => workbench("t").part(p.chart).part(p.label).part(p.head).part(p.roll)
  .edge(p.label.frame.text, p.chart.frame.plot, over).edge(p.head.frame.beats, p.roll.frame.grid, { scale: [1, 48], anchor: "min" });
const layoutOf = (w) => composedOf(w.build()).composed.layout;

test("a tree of splits, tabs and stacks composes to the layout kit/compose's calls give", () => {
  const make = () => { const p = parts(); return { parts: [p.chart, p.label, p.head, p.roll], ...p }; };
  const write = (c, p, way) => {
    const w = way.edge(way.edge(c, p.label.frame.text, p.chart.frame.plot, over), p.head.frame.beats, p.roll.frame.grid, { scale: [1, 48], anchor: "min" });
    if (way.old) return w.show(oldSplit("row", [3, 1], oldSplit("column", [1, 1], oldStack(p.chart.view.plot, p.label.view.title), oldStack(p.roll.view.grid, p.head.view.line)), oldTabs(p.chart.view.key, "controls")));
    return w.show({ dir: "row", items: [
      { share: 3, cell: { dir: "column", items: [{ share: 1, cell: { stack: [p.chart.view.plot, p.label.view.title] } }, { share: 1, cell: { stack: [p.roll.view.grid, p.head.view.line] } }] } },
      { share: 1, cell: { tabs: [p.chart.view.key, "controls"] } },
    ] });
  };
  const r = both("t", make, write);
  assert.equal(r.composed.layout.kind, "split");
});

test("a part as a leaf is its own layout, in a split or alone", () => {
  const p = parts();
  const alone = composedOf(start(p).show(p.chart).build()).composed;
  assert.equal(alone.show, "chart");
  assert.equal(alone.layout.kind, "tabs");
  const q = parts();
  const beside = composedOf(start(q).show({ dir: "row", items: [{ share: 2, cell: q.chart }, { share: 1, cell: q.label }] }).build()).composed;
  assert.equal(beside.show, null);
  assert.deepEqual(beside.layout.items.map((n) => [n.kind, n.items.map((v) => v.view)]), [["tabs", ["plot", "key"]], ["tabs", ["title"]]]);
});

test("a stacked view leaf carries hits: the item's, then the view's own, then marked", () => {
  const hitsOf = (w) => layoutOf(w).items.map((v) => v.hits);
  const p = parts();
  assert.deepEqual(hitsOf(start(p).show({ stack: [p.roll.view.grid, p.head.view.line] })), ["marked", "marked"]);
  const q = parts({ hits: "all" });
  assert.deepEqual(hitsOf(start(q).show({ stack: [q.roll.view.grid, q.head.view.line] })), ["marked", "all"]);
  const r = parts({ hits: "all" });
  assert.deepEqual(hitsOf(start(r).show({ stack: [{ view: r.roll.view.grid, hits: "all" }, { view: r.head.view.line, hits: "none" }] })), ["all", "none"]);
  const s = parts();
  assert.deepEqual(hitsOf(start(s).show({ stack: [s.chart.view.plot, { view: s.label.view.title }] })), ["marked", "marked"]);
});

test("a view placed alone has no hits, and a part's own stack has its views' hits", () => {
  const p = parts({ hits: "none" });
  assert.equal("hits" in layoutOf(start(p).show(p.head.view.line)), false);
  const G = tiny("pad", {}, { px: box(10, 10) });
  defineUI(G, { views: { back: { element: "pad-back", module: "./back.js", frame: "px" }, top: { element: "pad-top", module: "./top.js", frame: "px", hits: "all" } }, layout: stack("back", "top") });
  const a = G("a"), b = G("b");
  assert.deepEqual(layoutOf(workbench("t").part(a).show(a)).items.map((v) => v.hits), ["marked", "all"]);
  assert.deepEqual(layoutOf(workbench("t").part(b).show({ tabs: [b] })).items[0].items.map((v) => v.hits), ["marked", "all"]);
});

test("the stack is planned from the composed record: the label across the top of the chart", () => {
  const p = parts();
  const { composed } = composedOf(start(p).show({ stack: [p.chart.view.plot, p.label.view.title] }).build());
  const frames = { chart: { frames: { plot: { dims: 2 } }, extents: { plot: { min: [0, 0], max: [192, 128] } }, edges: [] }, label: { frames: { text: { dims: 2 } }, extents: { text: { min: [0, 0], max: [160, 24] } }, edges: [] }, head: null, roll: null };
  const plan = stackPlan({ ...composed, frames: composed.frames.slice(0, 1) }, composed.layout, (n) => frames[n]);
  assert.deepEqual(plan.items[1], { left: 0, top: 0, width: 160 / 192, height: 24 / 128, flip: [false, false] });
});

test("S405 at .show, with the place: a view placed twice, a stacked view with no frame, a part with no views in a tree", () => {
  const p = parts();
  let line = here(); const a = start(p).show({ tabs: [p.chart.view.plot, p.chart] });
  one(check(a), "S405", line, /key 'tabs', item 2: \.show: chart\.view\.plot is placed twice/);
  const q = parts();
  line = here(); const b = start(q).show({ tabs: ["controls", "controls"] });
  one(check(b), "S405", line, /'controls' is placed twice/);
  const r = parts();
  line = here(); const c = start(r).show({ stack: [r.chart.view.plot, r.chart.view.key] });
  one(check(c), "S405", line, /key 'stack', item 2: [\s\S]*chart\.view\.key is stacked and declares no frame/);
  const s = parts(), N = tiny("none", {});
  const n = N("n");
  line = here(); const d = start(s).part(n).show({ dir: "row", items: [{ share: 1, cell: s.chart }, { share: 1, cell: n }] });
  one(check(d), "S405", line, /key 'items', item 2, key 'cell'/, /declares no views/);
});

test("a stack's frames: S405 for a frame that is not 2-D, S256 for no extent, S251 with the .edge that would join them, at .show", () => {
  const p = parts();
  let line = here(); const a = start(p).show({ stack: [p.roll.view.grid, p.roll.view.bar] });
  one(check(a), "S405", line, /key 'stack', item 2/, /1 dims/);
  const q = parts();
  line = here(); const b = start(q).show({ stack: [q.chart.view.plot, q.head.view.line] });
  one(check(b), "S251", line, /key 'stack', item 2/, /\.edge\(head\.frame\.beats, chart\.frame\.plot, \{ scale: 1, anchor: "min" \}\)/);
  const G = tiny("bare", {}, { px: { dims: 2, note: "n" } });
  defineUI(G, { views: { v: { element: "bare-v", module: "./v.js", frame: "px" } } });
  const r = parts(), g = G("g");
  line = here(); const c = start(r).part(g).show({ stack: [r.chart.view.plot, g.view.v] });
  one(check(c), "S256", line, /key 'stack', item 2/, /declares no extent/);
});

test("what a shape can say of a tree is B004, and a view the part lacks B003", () => {
  const p = parts();
  const v = p.chart.view.plot, w = p.label.view.title;
  for (const [cell, says] of [
    [{ tabs: [] }, /at least 1/], [{ dir: "row", items: [{ share: 1, cell: v }] }, /at least 2/],
    [{ dir: "row", items: [{ share: 0, cell: v }, { share: 1, cell: w }] }, /not above 0/], [{ stack: [v] }, /at least 2/],
    [{ stack: [v, { tabs: [w] }] }, /./], [{ stack: [v, "controls"] }, /./], [{ stack: [v, { view: w, hits: "some" }] }, /"marked", "all", "none"/],
    [{ view: v, hits: "all" }, /./], ["controlz", /expected one of "editor"/], [{ dir: "diagonal", items: [{ share: 1, cell: v }, { share: 1, cell: w }] }, /"row", "column"/],
  ]) {
    const q = parts();
    const w2 = start(q), tree = rebind(cell, p, q);
    const line = here(); const x = w2.show(tree);
    const ds = errors(check(x));
    assert.equal(ds[0]?.code, "B004", `${JSON.stringify(cell)}: ${codes(ds)}`);
    assert.equal(ds[0].loc.start.line, line);
    assert.match(`${ds[0].message}\n${ds[0].tip}`, says);
  }
  const q = parts();
  const line = here(); const y = start(q).show({ tabs: [q.chart.view.plott] });
  one(check(y), "B003", line, /Did you mean 'plot'/);
});

/** The same tree over another set of parts: a view handle is one part's. */
function rebind(cell, from, to) {
  if (Array.isArray(cell)) return cell.map((c) => rebind(c, from, to));
  if (cell === from.chart.view.plot) return to.chart.view.plot;
  if (cell === from.label.view.title) return to.label.view.title;
  if (cell === null || typeof cell !== "object") return cell;
  return Object.fromEntries(Object.entries(cell).map(([k, c]) => [k, rebind(c, from, to)]));
}

test("a part named like a generated view is refused: the tree could not tell the two apart", () => {
  const A = tiny("prod", {});
  const a = A("state");
  const w = workbench("t");
  const line = here(); const x = w.part(a).show("state");
  assert.ok(check(x).some((d) => d.code === "S102" && d.loc.start.line === line));
});

test("a share written in the tree has an Argument address, and an override of it changes the layout", () => {
  const file = () => {
    const p = parts();
    return workbench("t").part(p.chart).part(p.label).part(p.head).part(p.roll)
      .show({ dir: "row", items: [{ share: 3, cell: p.chart.view.plot }, { share: 1, cell: p.label.view.title }] });
  };
  const built = run(file);
  assert.deepEqual(composedOf(built.record).composed.layout.fractions, [3, 1]);
  assert.equal(siteOf(built.record, "arg.t.show:0.items[1].share").value, 1);
  assert.deepEqual(composedOf(run(file, { args: { "t.show:0.items[1].share": 5 } }).record).composed.layout.fractions, [3, 5]);
});

test("a generated view alone is a layout", () => {
  const A = tiny("prod", { out: { o: out("f64") }, in: { i: port("f64") } });
  assert.deepEqual(layoutOf(workbench("t").part(A("a")).show("diagnostics")), { kind: "generated", name: "diagnostics" });
});

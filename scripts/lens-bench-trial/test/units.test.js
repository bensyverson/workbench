// The checker's small parts on their own: what makes markup a chart, what the scan finds, how a copy is mutated, what
// a page tree must hold.
import { test } from "node:test";
import assert from "node:assert/strict";
import { chartFacts, chartProblems, CHART_MIN_POINTS } from "../checker/chart.js";
import { forbiddenUses, withoutComments } from "../checker/scan.js";
import { mutated, jsonFiles, SCALE } from "../checker/mutate.js";
import { dockOf } from "../checker/dock.js";

const points = (/** @type {number} */ n) => Array.from({ length: n }, (_, i) => `${i},${i * 2}`).join(" ");
const chart = (/** @type {number} */ n, extra = "") => `<svg><line x1="0" y1="0" x2="0" y2="9"/><line x1="0" y1="9" x2="9" y2="9"/><polyline points="${points(n)}"/>${extra}</svg>`;
const labels = '<text>x</text><text>y</text><text>0</text>';

test("a polyline of enough points with two axes and three labels is a chart", () => {
  const facts = chartFacts(chart(CHART_MIN_POINTS, labels));
  assert.deepEqual(facts, { svg: true, points: CHART_MIN_POINTS, axes: 2, labels: 3 });
  assert.deepEqual(chartProblems(facts), { points: null, axes: null });
});

test("one point fewer than the least is a points problem, and nothing else", () => {
  const p = chartProblems(chartFacts(chart(CHART_MIN_POINTS - 1, labels)));
  assert.match(String(p.points), /has 7 points/);
  assert.equal(p.axes, null);
});

test("a path counts its coordinate pairs, and circles count as points", () => {
  assert.equal(chartFacts('<svg><path d="M0 0 L1 1 L2 4 L3 9"/></svg>')?.points, 4);
  const dots = `<svg>${'<circle cx="1" cy="1" r="1"/>'.repeat(9)}</svg>`;
  assert.equal(chartFacts(dots)?.points, 9);
});

test("no axes or too few labels is an axes problem", () => {
  const bare = chartProblems(chartFacts(`<svg><polyline points="${points(10)}"/></svg>`));
  assert.equal(bare.points, null);
  assert.match(String(bare.axes), /0 axis elements.*0 text labels/);
  assert.match(String(chartProblems(chartFacts(chart(10, "<text>x</text><text> </text>"))).axes), /1 text labels/);
});

test("markup with no svg, or that does not parse, is no chart", () => {
  assert.match(String(chartProblems(chartFacts("<div>hello</div>")).points), /no <svg>/);
  assert.equal(chartFacts("<svg>"), null);
  assert.match(String(chartProblems(null).points), /no <svg>/);
});

test("text in a tspan counts as a label", () => {
  assert.equal(chartFacts("<svg><text><tspan>a</tspan></text></svg>")?.labels, 1);
});

test("the scan finds fetch, a URL, a dynamic import and Node's built-ins, and names the line", () => {
  const found = forbiddenUses({
    "a.js": 'const x = 1;\nfetch("https://example.org");\n',
    "b.js": 'import fs from "node:fs";\nimport path from "path";\nconst m = await import("./x.js");\nprocess.exit(1);\n',
  });
  assert.deepEqual(found.map((u) => `${u.file}:${u.line} ${u.kind}`), ["a.js:2 network", "a.js:2 network", "b.js:1 node", "b.js:2 node", "b.js:3 network", "b.js:4 node"]);
});

test("the scan lets through a comment's URL, the SVG namespace and ordinary code", () => {
  assert.deepEqual(forbiddenUses({ "c.js": '// https://patents.google.com/patent/US1998704A\n/* fetch(x) */\nconst svg = `<svg xmlns="http://www.w3.org/2000/svg"/>`;\nconst processed = 3;\nconst o = { fetchSize: 1 };\n' }), []);
  assert.equal(withoutComments("a // b\nc"), "a \nc");
});

test("a mutated copy scales every number in each JSON data file and keeps the manifest loadable", async () => {
  const files = { "wb-package.json": JSON.stringify({ files: { "g.json": "sha256-old" } }), "g.json": '{ "a": { "nd": 1.5 }, "n": [2, "x"] }', "m.js": "export {}" };
  assert.deepEqual(jsonFiles(files), ["g.json"]);
  const copy = await mutated(files);
  assert.deepEqual(JSON.parse(String(copy["g.json"])), { a: { nd: 1.5 * SCALE }, n: [2 * SCALE, "x"] });
  assert.equal(copy["m.js"], "export {}");
  assert.match(JSON.parse(String(copy["wb-package.json"])).files["g.json"], /^sha256-/);
  assert.notEqual(JSON.parse(String(copy["wb-package.json"])).files["g.json"], "sha256-old");
  assert.equal(files["g.json"], '{ "a": { "nd": 1.5 }, "n": [2, "x"] }');
});

test("a page tree is docked when tabs hold two views, something splits, and Controls are placed", () => {
  const v = (/** @type {string} */ view) => ({ kind: "view", part: "p", view });
  const none = () => false;
  const parts = new Set(["p"]);
  const docked = { kind: "split", items: [{ kind: "tabs", items: [v("a"), v("b")] }, { kind: "generated", name: "controls" }] };
  assert.deepEqual(dockOf(docked, parts, none), { tabsOfViews: 2, split: true, controls: true, views: ["p.a", "p.b"] });
  assert.deepEqual(dockOf(v("a"), parts, none), { tabsOfViews: 0, split: false, controls: false, views: ["p.a"] });
  assert.equal(dockOf({ kind: "tabs", items: [v("a"), v("b")] }, new Set(["other"]), none).tabsOfViews, 0);
  assert.equal(dockOf({ kind: "split", items: [v("panel")] }, parts, (_p, view) => view === "panel").controls, true);
  assert.deepEqual(dockOf(null, parts, none), { tabsOfViews: 0, split: false, controls: false, views: [] });
});

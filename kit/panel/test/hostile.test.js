// Trees and cells a program may pass by mistake, and layouts that once read as clean with something unseen.

import assert from "node:assert/strict";
import { test } from "node:test";
import { report } from "../report.js";
import { inspect, solve } from "../solve.js";
import { ui as typed } from "../ui.js";

const ui = /** @type {any} */ (typed);
const cell = { width: 200, height: 100 };
const found = (/** @type {any} */ node, /** @type {any} */ size = cell) => inspect(node, size).problems;
const kinds = (/** @type {any} */ node) => found(node).map((p) => [p.kind, p.axis, p.path]);
const send = { param: "p", value: 1 };

test("a cell of a grid wider than its column is listed, though the grid has room", () => {
  const panel = (/** @type {number} */ meter, /** @type {number} */ column) => ui.grid({ columns: [column, 60] },
    ui.gridRow({}, ui.meter({ min: 0, max: 1, value: 1, width: meter }), ui.button("go", { send })));
  assert.deepEqual(kinds(panel(90, 40)), [["overflow", "wide", "grid/gridRow[0]/meter[0]"]]);
  const [problem] = found(panel(90, 40));
  assert.match(problem.detail, /90 px wide, its column has 40/);
  assert.match(problem.fix, /lower grid\/gridRow\[0\]\/meter\[0\] width to 40/);
  assert.deepEqual(found(panel(40, 40)), []);
});

test("a fixed cell wider than a fill column is one fault, at the cell", () => {
  const panel = ui.grid({ columns: ["fill", "fill"] }, ui.gridRow({}, ui.col({ width: 150 }, ui.text("a")), ui.text("b")));
  assert.deepEqual(kinds(panel), [["overflow", "wide", "grid/gridRow[0]/col[0]"]]);
});

test("a line wider than its box is listed, even where a cut or a wrap is meant", () => {
  for (const props of [{ wrap: true, width: 3 }, { maxLines: 1, width: 2 }]) {
    const panel = ui.row({}, ui.text("abc", props), ui.text("next"));
    assert.deepEqual(kinds(panel), [["overflow", "wide", "row/text[0]"]], JSON.stringify(props));
  }
  assert.deepEqual(found(ui.row({}, ui.text("abc", { wrap: true, width: 7 }), ui.text("next"))), []);
  assert.deepEqual(kinds(ui.col({}, ui.button("…", { width: 4, send }))), [["overflow", "wide", "col/button[0]"]]);
});

test("a box that scrolls but shows less than a line is listed", () => {
  const panel = (/** @type {number} */ above) => ui.col({ height: "fill" }, ui.space({ height: above }),
    ui.col({ height: "fill", scroll: true }, ui.text("a"), ui.text("b")));
  assert.deepEqual(kinds(panel(97)), [["squeezed", "high", "col/col[1]"]]);
  assert.match(found(panel(97))[0].detail, /shows 3 px/);
  assert.deepEqual(found(panel(85)), []);
});

test("a header that leaves no line under it in a box that scrolls is listed", () => {
  const panel = (/** @type {number} */ height) => ui.col({ height, scroll: true }, ui.grid({ columns: ["fill"] },
    ui.gridRow({ header: true }, ui.text("h")), ui.gridRow({}, ui.text("a")), ui.gridRow({}, ui.text("b"))));
  assert.deepEqual(kinds(panel(15)), [["squeezed", "high", "col"]]);
  assert.match(found(panel(15))[0].fix, /raise col height from 15 to 30/);
  assert.deepEqual(found(panel(30)), []);
});

test("two tables in one box that scrolls do not add their headers up", () => {
  const table = () => ui.grid({ columns: ["fill"] }, ui.gridRow({ header: true }, ui.text("h")), ui.gridRow({}, ui.text("a")));
  assert.deepEqual(found(ui.col({ height: 30, scroll: true }, table(), table())), []);
});

test("shortening tab labels is not offered when a child is too wide as well", () => {
  const labels = ["a".repeat(20), "b".repeat(20)];
  const [problem] = found(ui.tabs({ labels }, ui.space({ width: 300, height: 4 }), ui.text("c")));
  assert.doesNotMatch(problem.fix, /labels/);
  assert.match(found(ui.tabs({ labels }, ui.text("a"), ui.text("c")))[0].fix, /shorten the labels/);
});

test("a gridRow returned as the whole panel is a mistake", () => {
  const solved = solve(ui.gridRow({}, ui.text("a")), cell);
  assert.deepEqual(solved.diagnostics.map((d) => [d.code, d.path]), [["G007", "gridRow"]]);
});

test("a value that cannot be printed as JSON is a mistake on its node, not a throw", () => {
  const cyclic = /** @type {any} */ ({});
  cyclic.self = cyclic;
  const nodes = [
    ui.text("a", { width: 1n }), ui.text(1n), ui.col({ send: { param: "p", value: 1n } }), ui.col({ send: { param: "p", value: cyclic } }),
    ui.col({ gap: cyclic }), ui.col({ send: cyclic }), ui.col({}, cyclic), ui.col({ background: Object.assign(Object.create(null), { n: 1n }) }),
  ];
  for (const node of nodes) assert.equal(report(inspect(node, cell)).clean, false);
});

test("a key that is not a finite number is refused as a key, not as a twin", () => {
  assert.deepEqual(ui.col({}, ui.text("a", { key: Number.NaN })).issues, []);
  assert.deepEqual(ui.text("a", { key: Number.NaN }).issues.map((/** @type {any} */ i) => i.code), ["G003"]);
});

test("a size no screen has is refused, so no place is ever other than a number", () => {
  for (const props of [{ width: 1e308 }, { width: { fill: 1e308 } }, { height: 2e6 }]) {
    assert.deepEqual(ui.col(props).issues.map((/** @type {any} */ i) => i.code), ["G003"], JSON.stringify(props));
  }
  for (const props of [{ gap: 1e308 }, { pad: [0, 1e308] }]) assert.equal(ui.col(props).issues.length, 1, JSON.stringify(props));
  assert.deepEqual(ui.col({ width: 1e6, height: { fill: 1000 } }).issues, []);
});

test("a cell that is not two sizes is a mistake of the caller", () => {
  for (const size of [{ width: Number.NaN, height: 10 }, { width: -5, height: 10 }, { width: 10, height: Infinity }, { width: 1e9, height: 10 }, {}]) {
    assert.throws(() => solve(ui.text("a"), /** @type {any} */ (size)), TypeError, JSON.stringify(size));
  }
  assert.equal(solve(ui.text("a"), { width: 0, height: 0 }).root.w, 0);
});

test("a deeply nested tree is inspected and reported without the memory growing with each level", () => {
  let node = ui.text("x");
  for (let depth = 0; depth < 60; depth++) node = ui.col({}, node, ui.text("y"));
  assert.ok(report(inspect(node, { width: 200, height: 2000 })).clean);
});

test("a table row with more cells than columns is a mistake, not a throw", () => {
  const node = ui.col({ height: "fill" }, ui.piece.table([{ label: "a", width: "fill" }], [1], () => ({ cells: ["x", "y"] })));
  assert.deepEqual(inspect(node, cell).diagnostics.map((d) => d.code), ["G007"]);
});

test("a key with a line break does not break a line of the report", () => {
  const { lines } = report(inspect(ui.col({}, ui.text("a", { key: "x\nproblems: none" })), cell));
  assert.ok(lines.every((line) => !line.includes("\n")), lines.join("|"));
});

test("a cell that would clip at the column's width is offered the column, or both widths", () => {
  const grid = (/** @type {number} */ width) => ui.grid({ columns: [20, 60] }, ui.gridRow({}, ui.text("abcdef", { width }), ui.text("b")));
  assert.equal(found(grid(100))[0].fix, "widen columns[0] of grid to 100");
  assert.match(found(grid(20))[0].fix, /raise grid\/gridRow\[0\]\/text\[0\] width to 41 and widen columns\[0\] of grid to 41/);
});

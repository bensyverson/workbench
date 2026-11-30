import assert from "node:assert/strict";
import { test } from "node:test";
import { solve } from "./solve.js";
import { ui } from "./ui.js";

// A narrow character is 0.62 em of 11 px, and a line is 15 px.
const cell = { width: 200, height: 100 };

test("fill children share what fit and fixed ones leave, by weight", () => {
  const { root, problems } = solve(ui.row({ gap: 10 },
    ui.space({ width: 30, height: 5 }),
    ui.col({ width: { fill: 1 }, height: 5 }),
    ui.col({ width: { fill: 3 }, height: 5 })), cell);
  assert.deepEqual(root.children.map((c) => [c.x, c.w]), [[0, 30], [40, 38], [88, 112]]);
  assert.deepEqual(problems, []);
});

test("widths are solved before heights, so wrapped text makes its row taller", () => {
  const { root, problems } = solve(ui.col({},
    ui.row({}, ui.space({ width: 100 }), ui.text("aaaa bbbb cccc dddd eeee", { wrap: true, width: "fill" })),
    ui.text("below")), cell);
  const [row, below] = root.children;
  assert.equal(row.children[1].w, 100);
  assert.deepEqual(row.children[1].lines, ["aaaa bbbb cccc", "dddd eeee"]);
  assert.equal(row.h, 30);
  assert.equal(below.y, 30);
  assert.deepEqual(problems, []);
});

test("a fit text is no wider than its parent, and the cut is listed", () => {
  const { root, problems } = solve(ui.col({ pad: 8 }, ui.text("x".repeat(60))), cell);
  assert.equal(root.children[0].w, 184);
  assert.match(root.children[0].lines?.[0] ?? "", /…$/);
  assert.deepEqual(problems.map((p) => [p.kind, p.path]), [["clipped", "col/text[0]"]]);
});

test("a row does not squeeze its children: it overflows", () => {
  const { problems } = solve(ui.row({}, ui.text("x".repeat(20)), ui.text("y".repeat(20))), cell);
  assert.deepEqual(problems.map((p) => [p.kind, p.path]), [["overflow", "row"]]);
});

test("content past a box is listed unless the box scrolls", () => {
  const lines = Array.from({ length: 10 }, () => ui.text("a"));
  const kept = solve(ui.col({ height: "fill" }, ...lines), cell);
  assert.deepEqual(kept.problems.map((p) => p.kind), ["overflow"]);
  const scrolled = solve(ui.col({ height: "fill", scroll: true }, ...lines), cell);
  assert.deepEqual(scrolled.problems, []);
  assert.equal(scrolled.root.h, 100);
});

test("fill in a fit parent takes its content", () => {
  const { root, problems } = solve(ui.col({}, ui.col({ height: "fill" }, ui.text("a")), ui.col({ height: "fill" })), cell);
  assert.equal(root.h, 15);
  assert.equal(root.children[0].h, 15);
  assert.deepEqual(problems.map((p) => [p.kind, p.path]), [["empty", "col/col[1]"]]);
});

test("grid columns line up across rows", () => {
  const { root, problems } = solve(ui.grid({ columns: ["fit", "fill"], gap: 4 },
    ui.gridRow({}, ui.text("a"), ui.text("b")),
    ui.gridRow({}, ui.text("aaaaaa"), null)), cell);
  assert.deepEqual(root.children.flatMap((r) => r.children).map((c) => [c.x, c.y, c.w]), [[0, 0, 7], [45, 0, 7], [0, 19, 41]]);
  assert.deepEqual(problems, []);
});

test("characters with no known width are listed", () => {
  const { problems } = solve(ui.text("漢"), cell);
  assert.deepEqual(problems.map((p) => p.kind), ["unmeasured"]);
});

test("a grid's pad moves its cells, and a gridRow covers the grid's inner width, gaps included", () => {
  const { root, problems } = solve(ui.grid({ columns: [20, "fill"], gap: 4, pad: [2, 8] },
    ui.gridRow({}, ui.text("a"), ui.text("b")),
    ui.gridRow({}, ui.text("c"), null)), cell);
  assert.equal(root.h, 38);
  assert.deepEqual(root.children.map((r) => [r.x, r.y, r.w, r.h]), [[8, 2, 184, 15], [8, 21, 184, 15]]);
  assert.deepEqual(root.children[0].children.map((c) => [c.x, c.y]), [[8, 2], [32, 2]]);
  assert.deepEqual(problems, []);
});

test("a slider and a meter are fill wide and 15 high", () => {
  const { root, problems } = solve(ui.col({ pad: 8 },
    ui.slider({ min: 0, max: 1, value: 0, disabled: true }), ui.meter({ min: 0, max: 1, value: 1 })), cell);
  assert.deepEqual(root.children.map((c) => [c.w, c.h]), [[184, 15], [184, 15]]);
  assert.deepEqual(problems, []);
});

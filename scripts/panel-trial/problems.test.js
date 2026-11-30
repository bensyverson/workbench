import assert from "node:assert/strict";
import { test } from "node:test";
import { solve } from "./solve.js";
import { ui } from "./ui.js";

const cell = { width: 200, height: 100 };
const items = (/** @type {number} */ n) => Array.from({ length: n }, (_, i) => ui.text(`item ${i}`));
const only = (/** @type {ReturnType<typeof solve>} */ solved) => {
  assert.equal(solved.problems.length, 1, JSON.stringify(solved.problems.map((p) => [p.kind, p.path, p.detail])));
  return solved.problems[0];
};

test("content too tall for the cell names the box to scroll and every box that needs a height", () => {
  const panel = (/** @type {object} */ outer, /** @type {object} */ list) => ui.col(outer, ui.text("head"), ui.col(list, ...items(20)));
  const problem = only(solve(panel({}, {}), cell));
  assert.equal(problem.kind, "overflow");
  assert.match(problem.fix, /give col\/col\[1\] scroll: true and height: "fill"/);
  assert.match(problem.fix, /also give col height: "fill"/);
  assert.deepEqual(solve(panel({ height: "fill" }, { scroll: true, height: "fill" }), cell).problems, []);
});

test("a scrolling box in a fit parent is told which boxes need a height", () => {
  const problem = only(solve(ui.col({}, ui.col({ height: "fill", scroll: true }, ...items(20))), cell));
  assert.match(problem.fix, /give col height: "fill"/);
});

test("a grid too tall is wrapped in a scrolling col", () => {
  const grid = ui.grid({ columns: ["fill"] }, ...items(20).map((t) => ui.gridRow({}, t)));
  const problem = only(solve(ui.col({ height: "fill" }, ui.text("head"), grid), cell));
  assert.match(problem.fix, /put col\/grid\[1\] inside ui\.col\(\{ height: "fill", scroll: true \}/);
});

test("a row too wide names the child to let shrink", () => {
  const problem = only(solve(ui.row({}, ui.text("x".repeat(10)), ui.text("y".repeat(25))), cell));
  assert.match(problem.fix, /row\/text\[1\].*width: "fill"/);
  assert.deepEqual(solve(ui.row({}, ui.text("x".repeat(10)), ui.text("y".repeat(25), { width: "fill", maxLines: 1 })), cell).problems, []);
});

test("grid columns too wide name the column", () => {
  const problem = only(solve(ui.grid({ columns: [150, 100] }, ui.gridRow({}, ui.text("a"), ui.text("b"))), cell));
  assert.match(problem.fix, /columns\[0\] of grid from 150 to 100/);
});

test("clipped text in a grid names the column to widen, and offers maxLines", () => {
  const problem = only(solve(ui.grid({ columns: [30, "fill"] }, ui.gridRow({}, ui.text("abcdefgh"), null)), cell));
  assert.equal(problem.kind, "clipped");
  assert.match(problem.fix, /columns\[0\] of grid to 55/);
  assert.match(problem.fix, /maxLines: 1/);
});

test("clipped text elsewhere names the box that limits it", () => {
  const problem = only(solve(ui.row({}, ui.col({ width: 40 }, ui.text("abcdefghij"))), cell));
  assert.match(problem.fix, /row\/col\[0\]/);
  assert.match(problem.fix, /wrap: true/);
});

test("maxLines says a cut is meant: no clipped problem", () => {
  assert.deepEqual(solve(ui.text("x".repeat(60), { maxLines: 1 }), cell).problems, []);
  const { root, problems } = solve(ui.col({}, ui.text("aaaa ".repeat(30), { wrap: true, maxLines: 2 })), cell);
  assert.deepEqual(problems, []);
  assert.equal(root.children[0].h, 30);
  assert.equal(root.children[0].lines?.length, 2);
  assert.match(root.children[0].lines?.[1] ?? "", /…$/);
});

test("an empty box says where a size would come from", () => {
  const problem = only(solve(ui.col({}, ui.text("a"), ui.col({ height: "fill" })), cell));
  assert.equal(problem.kind, "empty");
  assert.match(problem.fix, /height/);
});

test("every kind of problem carries a fix", () => {
  const { problems } = solve(ui.col({}, ui.text("漢"), ui.text(""), ui.button("x".repeat(50), { disabled: true })), cell);
  assert.deepEqual([...new Set(problems.map((p) => p.kind))].sort(), ["clipped", "empty", "unmeasured"]);
  assert.ok(problems.every((p) => p.fix.length > 0));
});

test("a box that already says height fill is not told to say it again", () => {
  const problem = only(solve(ui.col({}, ui.col({ height: "fill" }, ui.col({ height: "fill", scroll: true }, ...items(20)))), cell));
  assert.equal(problem.fix, 'give col height: "fill"');
});

test("a col holding only a grid is told to scroll, not to be wrapped", () => {
  const grid = ui.grid({ columns: ["fill"] }, ...items(20).map((t) => ui.gridRow({}, t)));
  const problem = only(solve(ui.col({ height: "fill" }, ui.text("head"), ui.col({}, grid)), cell));
  assert.match(problem.fix, /give col\/col\[1\] scroll: true and height: "fill"/);
});

test("a meter or a slider too narrow to read is squeezed", () => {
  const bar = (/** @type {number} */ width) => ui.meter({ min: 0, max: 10, value: 10, width });
  const problem = only(solve(ui.row({}, bar(8)), cell));
  assert.equal(problem.kind, "squeezed");
  assert.match(problem.fix, /at least 32 px/);
  const slider = ui.slider({ min: 0, max: 10, value: 5, width: 31, send: { param: "p" } });
  assert.equal(only(solve(ui.row({}, slider), cell)).kind, "squeezed");
  assert.deepEqual(solve(ui.row({}, bar(32)), cell).problems, []);
});

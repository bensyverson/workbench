import assert from "node:assert/strict";
import { test } from "node:test";
import { inspect } from "../solve.js";
import { ui } from "../ui.js";

const cell = { width: 200, height: 100 };
const problems = (/** @type {any} */ node, /** @type {any} */ size = cell) => inspect(node, size).problems;
const items = (/** @type {number} */ n) => Array.from({ length: n }, (_, i) => ui.text(`item ${i}`));
const kinds = (/** @type {any[]} */ list) => list.map((p) => [p.kind, p.path]);
const only = (/** @type {any} */ node, /** @type {any} */ size = cell) => {
  const found = problems(node, size);
  assert.equal(found.length, 1, JSON.stringify(found.map((p) => [p.kind, p.path, p.detail])));
  return found[0];
};
const long = "x".repeat(60);

test("a fit text cut short is listed", () => {
  const problem = only(ui.col({ pad: 8 }, ui.text(long)));
  assert.deepEqual([problem.kind, problem.path, problem.number], ["clipped", "col/text[0]", 1]);
  assert.match(problem.detail, /needs 410 px, has 184/);
});

test("a row does not squeeze its children: it overflows", () => {
  assert.deepEqual(kinds(problems(ui.row({}, ui.text("x".repeat(20)), ui.text("y".repeat(20))))), [["overflow", "row"]]);
});

test("content past a box is listed unless the box scrolls", () => {
  const lines = () => items(10);
  assert.deepEqual(kinds(problems(ui.col({ height: "fill" }, ...lines()))), [["overflow", "col"]]);
  assert.deepEqual(problems(ui.col({ height: "fill", scroll: true }, ...lines())), []);
});

test("a box of no width or height is listed, a space never", () => {
  assert.deepEqual(kinds(problems(ui.col({}, ui.text("a"), ui.col({ height: "fill" }), ui.space({})))), [["empty", "col/col[1]"]]);
});

test("a meter or a slider too narrow to read is squeezed, from 32 px it is not", () => {
  const bar = (/** @type {number} */ width) => ui.meter({ min: 0, max: 10, value: 10, width });
  assert.equal(only(ui.row({}, bar(8))).kind, "squeezed");
  assert.equal(only(ui.row({}, ui.slider({ min: 0, max: 10, value: 5, width: 31, send: { param: "p" } }))).kind, "squeezed");
  assert.deepEqual(problems(ui.row({}, bar(32))), []);
});

test("characters with no known width are listed, in a text, a button and tab labels", () => {
  const found = problems(ui.col({}, ui.text("漢"), ui.button("😀", { disabled: true }), ui.tabs({ labels: ["ת"] }, ui.text("a"))));
  assert.deepEqual(found.map((p) => p.kind), ["unmeasured", "unmeasured", "unmeasured"]);
  assert.ok(found.every((p) => p.fix.length > 0));
});

test("maxLines says a cut is meant: no clipped problem", () => {
  assert.deepEqual(problems(ui.text(long, { maxLines: 1 })), []);
  const { root, problems: found } = inspect(ui.col({}, ui.text("aaaa ".repeat(30), { wrap: true, maxLines: 2 })), cell);
  assert.deepEqual(found, []);
  assert.equal(root.children[0].h, 30);
  assert.equal(root.children[0].lines?.length, 2);
  assert.match(root.children[0].lines?.[1].text ?? "", /…$/);
});

test("content too tall for the cell names the box to scroll and every box that needs a height", () => {
  const panel = (/** @type {any} */ outer, /** @type {any} */ list) => ui.col(outer, ui.text("head"), ui.col(list, ...items(20)));
  const problem = only(panel({}, {}));
  assert.equal(problem.kind, "overflow");
  assert.match(problem.fix, /give col\/col\[1\] scroll: true and height: "fill"/);
  assert.match(problem.fix, /also give col height: "fill"/);
  assert.deepEqual(problems(panel({ height: "fill" }, { scroll: true, height: "fill" })), []);
});

test("a box that already says height fill is not told to say it again", () => {
  const problem = only(ui.col({}, ui.col({ height: "fill" }, ui.col({ height: "fill", scroll: true }, ...items(20)))));
  assert.equal(problem.fix, 'give col height: "fill"');
});

test("a grid too tall is wrapped in a scrolling col", () => {
  const grid = ui.grid({ columns: ["fill"] }, ...items(20).map((t) => ui.gridRow({}, t)));
  assert.match(only(ui.col({ height: "fill" }, ui.text("head"), grid)).fix, /put col\/grid\[1\] inside ui\.col\(\{ height: "fill", scroll: true \}/);
});

test("a row too wide names the child to let shrink", () => {
  const problem = only(ui.row({}, ui.text("x".repeat(10)), ui.text("y".repeat(25))));
  assert.match(problem.fix, /row\/text\[1\].*width: "fill"/);
  assert.deepEqual(problems(ui.row({}, ui.text("x".repeat(10)), ui.text("y".repeat(25), { width: "fill", maxLines: 1 }))), []);
});

test("grid columns too wide name the column", () => {
  assert.match(only(ui.grid({ columns: [150, 100] }, ui.gridRow({}, ui.text("a"), ui.text("b")))).fix, /columns\[0\] of grid from 150 to 100/);
});

test("clipped text in a grid names the column to widen, and offers maxLines", () => {
  const problem = only(ui.grid({ columns: [30, "fill"] }, ui.gridRow({}, ui.text("abcdefgh"), null)));
  assert.match(problem.fix, /widen columns\[0\] of grid to 55/);
  assert.match(problem.fix, /maxLines: 1/);
});

test("an empty box says where a size would come from", () => {
  const problem = only(ui.col({}, ui.text("a"), ui.col({ height: "fill" })));
  assert.equal(problem.kind, "empty");
  assert.match(problem.fix, /height|leave/);
});

/** The round-two planted panel: a row whose meter has what the others leave. @param {any} owner */
const jobs = (owner) => {
  const job = (/** @type {number} */ i, /** @type {string} */ name) => ui.row({ key: i, gap: 6 },
    ui.text(name, { width: 70 }), owner(), ui.text("finished"), ui.meter({ min: 0, max: 100, value: 10 }));
  return problems(ui.col({ pad: 8 }, job(1, "intro"), job(2, "title-sequence-final")), { width: 360, height: 180 });
};

test("a fix is offered only if solving with it adds no new problem: a raise that pushes others out is not", () => {
  const found = jobs(() => ui.text("the owner of this render job!"));
  const clipped = found.find((p) => p.kind === "clipped" && p.path === "col/row[1]/text[0]");
  assert.ok(clipped, JSON.stringify(found));
  assert.doesNotMatch(clipped.fix, /width to 137/);
  assert.match(clipped.fix, /set wrap: true on col\/row\[1\]\/text\[0\]; or maxLines: 1 on \S+ if the cut is meant/);
});

test("a raise that only works with another box narrowed says both", () => {
  const found = jobs(() => ui.text("owner", { width: 200 }));
  const clipped = found.find((p) => p.kind === "clipped");
  assert.match(clipped?.fix ?? "", /raise col\/row\[1\]\/text\[0\] width to 137 and lower \S+ width from 200 to 133/);
});

test("a fix that solving shows to work is applied by the reader and leaves no new problem", () => {
  const panel = (/** @type {number} */ width) => ui.row({}, ui.col({ width }, ui.text("abcdefghij")), ui.space({}));
  const problem = only(panel(40));
  assert.match(problem.fix, /widen row\/col\[0\] from 40 to 69/);
  assert.deepEqual(problems(panel(69)), []);
});

test("two rows of one column are one problem with one width", () => {
  const grid = ui.grid({ columns: [20, "fill"] },
    ui.gridRow({}, ui.text("abcdef"), null),
    ui.gridRow({}, ui.text("abcdefghij"), null));
  const problem = only(grid);
  assert.equal(problem.paths.length, 2);
  assert.match(problem.fix, /widen columns\[0\] of grid to 69/);
});

test("siblings that differ only in data share one problem with a count", () => {
  const found = problems(ui.col({ height: "fill", scroll: true }, ...Array.from({ length: 50 }, (_, i) => ui.row({ key: i }, ui.col({ width: 30 }, ui.text(`a long name ${i}`))))));
  assert.equal(found.length, 1, JSON.stringify(found.map((p) => p.path)));
  assert.equal(found[0].paths.length, 50);
});

test("a problem below what a scrolling box shows is marked unseen", () => {
  const found = problems(ui.col({ height: "fill", scroll: true }, ui.space({ height: 200 }), ui.text(long)));
  assert.deepEqual(found.map((p) => [p.kind, p.unseen]), [["clipped", true]]);
});

test("when no single change works, the fix says so and offers no number to try", () => {
  // Four wide fixed boxes in a row, none of which can give up the room alone.
  const problem = only(ui.row({}, ...Array.from({ length: 4 }, () => ui.space({ width: 80, height: 4 }))));
  assert.match(problem.fix, /no one change/);
  assert.match(problem.fix, /120 px/);
});

test("every kind of problem carries a fix", () => {
  const found = problems(ui.col({}, ui.text("漢"), ui.text(""), ui.button("x".repeat(50), { disabled: true })));
  assert.deepEqual([...new Set(found.map((p) => p.kind))].sort(), ["clipped", "empty", "unmeasured"]);
  assert.ok(found.every((p) => p.fix.length > 0));
});

test("inspecting leaves the tree as it was", () => {
  const tree = ui.col({}, ui.text(long), ui.col({ height: "fill" }, ...items(20)));
  const before = JSON.stringify(tree);
  inspect(tree, cell);
  assert.equal(JSON.stringify(tree), before);
});

test("two like rows are one problem with one width, though the tree prints both", () => {
  const row = (/** @type {number} */ i, /** @type {number} */ wide) => ui.row({ key: i }, ui.text("a", { width: 20 }), ui.text("b", { width: wide }));
  const found = problems(ui.col({}, row(1, 200), row(2, 200)));
  assert.equal(found.length, 1, JSON.stringify(found.map((p) => [p.path, p.fix])));
  assert.equal(found[0].paths.length, 2);
  assert.match(found[0].fix, /from 200 to 180/);
});

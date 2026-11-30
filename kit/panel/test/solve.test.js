import assert from "node:assert/strict";
import { test } from "node:test";
import { SCROLLBAR } from "../layout.js";
import { solve } from "../solve.js";
import { ui } from "../ui.js";

// A narrow character is 0.62 em of 11 px, and a line is 15 px.
const cell = { width: 200, height: 100 };
const boxes = (/** @type {any} */ node, /** @type {any} */ size = cell) => solve(node, size).root;
const place = (/** @type {any} */ b) => [b.x, b.y, b.w, b.h];

test("fill children share what fit and fixed ones leave, by weight", () => {
  const root = boxes(ui.row({ gap: 10 },
    ui.space({ width: 30, height: 5 }),
    ui.col({ width: { fill: 1 }, height: 5 }),
    ui.col({ width: { fill: 3 }, height: 5 })));
  assert.deepEqual(root.children.map((c) => [c.x, c.w]), [[0, 30], [40, 38], [88, 112]]);
});

test("widths are solved before heights, so wrapped text makes its row taller", () => {
  const root = boxes(ui.col({},
    ui.row({}, ui.space({ width: 100 }), ui.text("aaaa bbbb cccc dddd eeee", { wrap: true, width: "fill" })),
    ui.text("below")));
  const [row, below] = root.children;
  assert.deepEqual(row.children[1].lines, [{ text: "aaaa bbbb cccc", x: 100, y: 0, w: 96 }, { text: "dddd eeee", x: 100, y: 15, w: 62 }]);
  assert.equal(row.h, 30);
  assert.equal(below.y, 30);
});

test("a fit text is no wider than its parent, and is cut", () => {
  const root = boxes(ui.col({ pad: 8 }, ui.text("x".repeat(60))));
  assert.equal(root.children[0].w, 184);
  assert.equal(root.children[0].text, "x".repeat(60));
  assert.match(root.children[0].lines?.[0].text ?? "", /…$/);
});

test("fill in a fit parent takes its content", () => {
  const root = boxes(ui.col({}, ui.col({ height: "fill" }, ui.text("a")), ui.col({ height: "fill" })));
  assert.equal(root.h, 15);
  assert.equal(root.children[0].h, 15);
  assert.equal(root.children[1].h, 0);
});

test("the outer node is as wide as the cell and as high as its content, or the cell with fill", () => {
  assert.deepEqual(place(boxes(ui.col({}, ui.text("a")))), [0, 0, 200, 15]);
  assert.deepEqual(place(boxes(ui.col({ height: "fill" }, ui.text("a")))), [0, 0, 200, 100]);
});

test("justifyContent and alignItems place children", () => {
  const space = () => ui.space({ width: 20, height: 10 });
  const at = (/** @type {any} */ props) => boxes(ui.row({ height: 30, ...props }, space(), space())).children.map((c) => [c.x, c.y]);
  assert.deepEqual(at({}), [[0, 0], [20, 0]]);
  assert.deepEqual(at({ justifyContent: "center", alignItems: "center" }), [[80, 10], [100, 10]]);
  assert.deepEqual(at({ justifyContent: "end", alignItems: "end" }), [[160, 20], [180, 20]]);
  assert.deepEqual(at({ justifyContent: "space_between" }), [[0, 0], [180, 0]]);
});

test("grid columns line up across rows, and a gridRow covers the grid's inner width", () => {
  const root = boxes(ui.grid({ columns: [20, "fill"], gap: 4, pad: [2, 8] },
    ui.gridRow({}, ui.text("a"), ui.text("b")),
    ui.gridRow({}, ui.text("c"), null)));
  assert.equal(root.h, 38);
  assert.deepEqual(root.columns, [20, 160]);
  assert.deepEqual(root.children.map(place), [[8, 2, 184, 15], [8, 21, 184, 15]]);
  assert.deepEqual(root.children[0].children.map((c) => [c.x, c.y, c.col]), [[8, 2, 0], [32, 2, 1]]);
});

test("a gridRow's cells are named by their column", () => {
  const root = boxes(ui.grid({ columns: [30, 30] }, ui.gridRow({}, null, ui.text("a"))));
  assert.equal(root.children[0].children[0].path, "grid/gridRow[0]/text[1]");
});

test("a header row sits where its row does, and says it stays", () => {
  const root = boxes(ui.col({ height: "fill", scroll: true }, ui.grid({ columns: ["fill"] }, ui.gridRow({ header: true }, ui.text("h")), ui.gridRow({}, ui.text("a")))));
  assert.equal(root.children[0].children[0].props.header, true);
  assert.deepEqual(root.children[0].children.map((r) => r.y), [0, 15]);
});

test("a slider and a meter are fill wide and 15 high", () => {
  const root = boxes(ui.col({ pad: 8 }, ui.slider({ min: 0, max: 1, value: 0, disabled: true }), ui.meter({ min: 0, max: 1, value: 1 })));
  assert.deepEqual(root.children.map((c) => [c.w, c.h]), [[184, 15], [184, 15]]);
});

test("a button is 19 high, its label's width plus 8 px each side, and its label is placed", () => {
  const button = boxes(ui.col({}, ui.button("abc", { disabled: true }))).children[0];
  assert.deepEqual(place(button), [0, 0, 37, 19]);
  assert.deepEqual(button.lines, [{ text: "abc", x: 8, y: 2, w: 21 }]);
});

test("a text's align places its lines", () => {
  const line = (/** @type {any} */ align) => boxes(ui.col({}, ui.text("ab", { width: "fill", align }))).children[0].lines?.[0].x;
  assert.deepEqual([line("start"), line("center"), line("end")], [0, 93, 186]);
});

test("tabs hold every child below a strip, and place the labels", () => {
  const tabs = boxes(ui.tabs({ labels: ["ab", "c"] }, ui.text("x"), ui.col({}, ui.text("y"), ui.text("z"))));
  assert.equal(tabs.h, 19 + 30);
  assert.deepEqual(tabs.children.map(place), [[0, 19, 7, 15], [0, 19, 200, 30]]);
  assert.deepEqual(tabs.strip, [
    { x: 0, y: 0, w: 26, h: 19, label: { text: "ab", x: 6, y: 2, w: 14 } },
    { x: 26, y: 0, w: 19, h: 19, label: { text: "c", x: 32, y: 2, w: 7 } },
  ]);
});

test("a scrolling box says how high its content is, and keeps its height", () => {
  const lines = Array.from({ length: 10 }, () => ui.text("a"));
  const root = boxes(ui.col({ height: "fill", scroll: true, pad: 2 }, ...lines));
  assert.equal(root.h, 100);
  assert.equal(root.content, 154);
  assert.equal(root.children[9].y, 137);
});

test("a scrolling box keeps a gutter for its bar at its right, whether or not it holds more than it shows", () => {
  for (const n of [1, 30]) {
    const root = boxes(ui.col({ height: "fill", scroll: true, pad: 2 }, ...Array.from({ length: n }, () => ui.row({}, ui.space({ width: "fill", height: 15 })))));
    assert.equal(root.w, 200);
    assert.deepEqual([root.children[0].x, root.children[0].w], [2, 200 - 4 - SCROLLBAR]);
    assert.equal(root.children[0].children[0].w, 200 - 4 - SCROLLBAR);
  }
});

test("a scrolling box as wide as its content is wider by the gutter", () => {
  const root = boxes(ui.row({},
    ui.col({ width: "fit", height: "fill", scroll: true }, ui.text("abc")),
    ui.row({ width: "fit", height: 20, scroll: true, pad: 3 }, ui.space({ width: 40 }))));
  const [col, row] = root.children;
  assert.deepEqual([col.w - col.children[0].w, row.w], [SCROLLBAR, 40 + 6 + SCROLLBAR]);
});

test("a scrolling row or col puts what is at its end short of the gutter", () => {
  const row = boxes(ui.row({ height: 40, scroll: true, justifyContent: "end" }, ui.space({ width: 30, height: 5 })));
  assert.equal(row.children[0].x, 200 - SCROLLBAR - 30);
  const col = boxes(ui.col({ height: 40, scroll: true, alignItems: "end" }, ui.space({ width: 30, height: 5 })));
  assert.equal(col.children[0].x, 200 - SCROLLBAR - 30);
});

test("what the solver returns is plain data", () => {
  const solved = solve(ui.col({}, ui.button("a", { send: { param: "p", value: 1 } }), ui.tabs({ labels: ["t"] }, ui.text("b"))), cell);
  assert.deepEqual(JSON.parse(JSON.stringify(solved)), solved);
  assert.deepEqual(solved.cell, cell);
  assert.deepEqual(solved.root.children[0].props.send, { param: "p", value: 1 });
});

test("every structural mistake of a tree comes with its path", () => {
  const solved = solve(ui.col({}, ui.col({}, ui.text("a", /** @type {any} */ ({ colour: "ink" })))), cell);
  assert.deepEqual(solved.diagnostics.map((d) => [d.code, d.severity, d.path]), [["G002", "error", "col/col[0]/text[0]"]]);
  assert.ok(solved.diagnostics[0].fix);
});

test("solving something that is not a node is a mistake of the caller", () => {
  assert.throws(() => solve(/** @type {any} */ ({ type: "col" }), cell), TypeError);
});

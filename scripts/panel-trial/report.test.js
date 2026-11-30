import assert from "node:assert/strict";
import { test } from "node:test";
import { report } from "./report.js";
import { solve } from "./solve.js";
import { ui } from "./ui.js";

const cell = { width: 200, height: 100 };
const lines = (/** @type {import("./ui.js").UiNode} */ node) => {
  const { root, problems } = solve(node, cell);
  return report(root, problems).lines;
};
const rows = (/** @type {number} */ n, /** @type {(i: number) => import("./ui.js").UiNode} */ make) => Array.from({ length: n }, (_, i) => make(i));
const stock = (/** @type {number} */ i) => ui.row({ key: i, send: { param: "p", value: i } }, ui.text(`item ${i}`), ui.text(String(i)));

test("siblings that differ only in data print once, with a count", () => {
  const out = lines(ui.col({ height: "fill", scroll: true }, ...rows(200, stock)));
  assert.ok(out.length < 12, out.join("\n"));
  assert.ok(out.some((l) => l.includes("199 more like col/row[0]")), out.join("\n"));
});

test("siblings that look different each print, and a few alike are not collapsed", () => {
  const out = lines(ui.col({}, ui.text("a", { bold: true }), ui.text("b"), ui.text("c"), ui.text("d")));
  assert.equal(out.filter((l) => l.trim().startsWith("text")).length, 4);
});

test("a problem repeated across them is one line with a count and its fix", () => {
  const out = lines(ui.col({ height: "fill", scroll: true }, ...rows(50, (i) => ui.row({ key: i }, ui.col({ width: 30 }, ui.text(`a long name ${i}`))))));
  const found = out.slice(out.indexOf("problems:") + 1);
  assert.equal(found.length, 2, out.join("\n"));
  assert.match(found[0], /^ {2}1 clipped {2}\S+ and 49 more like it/);
  assert.match(found[1], /^ {4}fix: /);
});

test("an error repeated across them is one line with a count", () => {
  const out = lines(ui.col({}, ...rows(10, (i) => ui.text(String(i), /** @type {object} */ ({ colour: "ink" })))));
  const errors = out.slice(out.indexOf("errors:") + 1, out.findIndex((l) => l.startsWith("problems")));
  assert.equal(errors.length, 2, out.join("\n"));
  assert.match(errors[0], /L004 .*and 9 more like it/);
});

test("a box scrolled out of sight is marked", () => {
  const out = lines(ui.col({ height: "fill", scroll: true }, ui.space({ height: 120 }), ui.text("below"), ...rows(8, stock)));
  assert.match(out.find((l) => l.includes('"below"')) ?? "", /\(scrolled out of sight\)/);
  assert.doesNotMatch(out[0], /out of sight/);
  assert.ok(out.some((l) => /7 more like col\/row\[2\].*8 of 8 scrolled out of sight/.test(l)), out.join("\n"));
});

test("a grid prints its rows, and a path names a cell by its column", () => {
  const out = lines(ui.grid({ columns: [30, 30] }, ui.gridRow({ background: "shade" }, null, ui.text("abcdefgh"))));
  assert.match(out[1], /^ {2}gridRow 0,0 200x15 background=shade/);
  assert.ok(out.some((l) => l.includes("clipped  grid/gridRow[0]/text[1]")), out.join("\n"));
});

test("a slider and a meter print their numbers", () => {
  const out = lines(ui.col({}, ui.slider({ min: 0, max: 10, value: 3, send: { param: "p" } }), ui.meter({ min: 0, max: 1, value: 1 })));
  assert.match(out[1], /slider 0,0 200x15 min=0 max=10 value=3 send=/);
  assert.match(out[2], /meter 0,15 200x15 min=0 max=1 value=1/);
});

test("a fault repeated across rows that differ in color is still one line", () => {
  const out = lines(ui.col({ height: "fill", scroll: true }, ...rows(8, (i) => ui.row({ key: i, background: i % 2 ? "shade" : "paper" }, ui.col({ width: 30 }, ui.text("a long name"))))));
  const found = out.slice(out.indexOf("problems:") + 1);
  assert.equal(found.length, 2, out.join("\n"));
  assert.match(found[0], /and 7 more like it/);
});

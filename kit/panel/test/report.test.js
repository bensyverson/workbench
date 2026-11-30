import assert from "node:assert/strict";
import { test } from "node:test";
import { report } from "../report.js";
import { inspect } from "../solve.js";
import { ui } from "../ui.js";

const cell = { width: 200, height: 100 };
const lines = (/** @type {any} */ node) => report(inspect(node, cell)).lines;
const rows = (/** @type {number} */ n, /** @type {(i: number) => any} */ make) => Array.from({ length: n }, (_, i) => make(i));
const stock = (/** @type {number} */ i) => ui.row({ key: i, send: { param: "p", value: i } }, ui.text(`item ${i}`), ui.text(String(i)));

test("the tree prints each box's place, its string and its props", () => {
  const out = lines(ui.col({ pad: 8 }, ui.text("hi", { color: "dim" }), ui.grid({ columns: [24, "fill"] }, ui.gridRow({ header: true }, ui.text("a"), null))));
  assert.deepEqual(out.slice(0, 5), [
    "col 0,0 200x46 pad=8",
    '  text 8,8 14x15 "hi" color=dim',
    "  grid 8,23 184x15 columns=24,160",
    '    gridRow 8,23 184x15 header',
    '      text 8,23 7x15 "a"',
  ]);
  assert.equal(out.at(-1), "problems: none");
});

test("clean is true only with no error and no problem", () => {
  assert.equal(report(inspect(ui.text("a"), cell)).clean, true);
  assert.equal(report(inspect(ui.text("x".repeat(60)), cell)).clean, false);
  assert.equal(report(inspect(ui.text("a", /** @type {any} */ ({ colour: "ink" })), cell)).clean, false);
});

test("a wrapped text prints its whole string, then each line", () => {
  const out = lines(ui.col({}, ui.text("aaaa bbbb cccc dddd eeee ffff gggg", { wrap: true })));
  assert.match(out[1], /"aaaa bbbb cccc dddd eeee ffff gggg" wrap/);
  assert.match(out[2], /^ {4}\| aaaa bbbb cccc/);
});

test("siblings that differ only in data print once, with a count", () => {
  const out = lines(ui.col({ height: "fill", scroll: true }, ...rows(200, stock)));
  assert.ok(out.length < 12, out.join("\n"));
  assert.ok(out.some((l) => l.includes("199 more like col/row[0]")), out.join("\n"));
});

test("siblings that look different each print, and a few alike are not collapsed", () => {
  const out = lines(ui.col({}, ui.text("a", { bold: true }), ui.text("b"), ui.text("c"), ui.text("d")));
  assert.equal(out.filter((l) => l.trim().startsWith("text")).length, 4);
});

test("a scrolling box says how high its content is, and a box below it is marked", () => {
  const out = lines(ui.col({ height: "fill", scroll: true }, ui.space({ height: 120 }), ui.text("below"), ...rows(8, stock)));
  assert.match(out[0], /\(content \d+ high\)/);
  assert.match(out.find((l) => l.includes('"below"')) ?? "", /\(scrolled out of sight\)/);
  assert.ok(out.some((l) => /7 more like col\/row\[2\].*8 of 8 scrolled out of sight/.test(l)), out.join("\n"));
});

test("a header row in a scrolling box is never marked out of sight", () => {
  const out = lines(ui.col({ height: "fill", scroll: true }, ui.space({ height: 200 }), ui.grid({ columns: ["fill"] }, ui.gridRow({ header: true }, ui.text("h")))));
  assert.doesNotMatch(out.find((l) => l.includes("gridRow")) ?? "", /out of sight/);
});

test("tabs print every child under its label", () => {
  const out = lines(ui.tabs({ labels: ["one", "two"] }, ui.text("a"), ui.text("b")));
  assert.deepEqual(out.filter((l) => l.startsWith("  tab ")), ['  tab "one"', '  tab "two"']);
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

test("a problem prints its number, kind, path, count, detail and fix", () => {
  const out = lines(ui.col({ height: "fill", scroll: true }, ...rows(50, (i) => ui.row({ key: i, background: i % 2 ? "shade" : "paper" }, ui.col({ width: 30 }, ui.text("a long name"))))));
  const found = out.slice(out.indexOf("problems:") + 1);
  assert.equal(found.length, 2, out.join("\n"));
  assert.match(found[0], /^ {2}1 clipped {2}\S+ and 49 more like it {2}"a long name" needs 76 px, has 30$/);
  assert.match(found[1], /^ {4}fix: /);
});

test("an error repeated across like boxes is one line with a count", () => {
  const out = lines(ui.col({}, ...rows(10, (i) => ui.text(String(i), /** @type {any} */ ({ colour: "ink" })))));
  const errors = out.slice(out.indexOf("errors:") + 1, out.findIndex((l) => l.startsWith("problems")));
  assert.equal(errors.length, 2, out.join("\n"));
  assert.match(errors[0], /G002 .*and 9 more like it/);
  assert.match(errors[1], /^ {4}fix: /);
});

import assert from "node:assert/strict";
import { test } from "node:test";
import { ui } from "./ui.js";

const row = (/** @type {unknown} */ props, /** @type {unknown[]} */ ...cells) => ui.gridRow(props, ...cells);
const codes = (/** @type {import("./ui.js").UiNode} */ node) => node.issues.map((i) => i.code);
const send = { param: "p", value: 1 };

test("a grid takes gridRows, which take key, send, background and line", () => {
  const r = row({ key: "a", send, background: "shade", line: "bottom" }, ui.text("a"), null);
  const grid = ui.grid({ columns: ["fit", "fill"], gap: 2, pad: 4 }, r, null);
  assert.deepEqual([codes(grid), codes(r)], [[], []]);
  assert.equal(grid.children.length, 1);
  assert.equal(r.cells.length, 2);
});

test("an array row, a stray node and a row of the wrong length are refused", () => {
  const grid = ui.grid({ columns: ["fit"] }, [ui.text("a")], ui.text("b"), row({}, ui.text("c"), ui.text("d")), row({}, ui.text("e")));
  assert.deepEqual(codes(grid), ["L009", "L009", "L009"]);
  assert.match(grid.issues[0].fix, /ui\.gridRow\(/);
  assert.equal(grid.children.length, 1);
});

test("a gridRow outside a grid is refused", () => {
  assert.deepEqual(codes(ui.col({}, row({}, ui.text("a")))), ["L009"]);
});

test("two gridRows of one grid may not share a key", () => {
  assert.deepEqual(codes(ui.grid({ columns: ["fit"] }, row({ key: 1 }, null), row({ key: 1 }, null))), ["L013"]);
});

test("background replaced the fill prop, and shade the color fill", () => {
  assert.deepEqual(codes(ui.col({ background: "shade" })), []);
  const old = ui.col({ fill: "paper" });
  assert.deepEqual(codes(old), ["L004"]);
  assert.match(old.issues[0].fix, /background/);
  assert.deepEqual(codes(ui.text("a", { color: "fill" })), ["L006"]);
  assert.deepEqual(codes(ui.col({ width: "fill" })), []);
});

test("maxLines is a whole number of 1 or more, and more than 1 needs wrap", () => {
  assert.deepEqual(codes(ui.text("a", { maxLines: 1 })), []);
  assert.deepEqual(codes(ui.text("a", { wrap: true, maxLines: 3 })), []);
  assert.deepEqual(codes(ui.text("a", { maxLines: 0 })), ["L005"]);
  assert.deepEqual(codes(ui.text("a", { maxLines: 2 })), ["L005"]);
});

test("a disabled button needs no send; any other button does", () => {
  assert.deepEqual(codes(ui.button("a", { disabled: true })), []);
  assert.deepEqual(codes(ui.button("a", { disabled: true, send })), []);
  assert.deepEqual(codes(ui.button("a", { disabled: false })), ["L008"]);
  assert.deepEqual(codes(ui.button("a")), ["L008"]);
});

test("a slider's send leaves the value out", () => {
  const slider = (/** @type {unknown} */ s) => ui.slider({ min: 0, max: 10, value: 5, step: 1, send: s });
  for (const good of [{ param: "p" }, { edit: "arg.a" }, { control: "c" }, { control: "c", field: "f", value: { g: 1 } }]) {
    assert.deepEqual(codes(slider(good)), [], JSON.stringify(good));
  }
  const bad = [
    { param: "p", value: 1 }, { edit: "arg.a", value: 1 }, { edit: "a" }, { act: "a" },
    { control: "c", field: "f", value: { f: 1 } }, { control: "c", value: { value: 1 } }, { control: "c", field: 2 },
  ];
  for (const send of bad) assert.deepEqual(codes(slider(send)), ["L008"], JSON.stringify(send));
  assert.deepEqual(codes(ui.col({ send: { param: "p" } })), ["L008"]);
});

test("a slider needs min, max, value and a send unless it is disabled", () => {
  assert.deepEqual(codes(ui.slider({ min: 0, max: 1, value: 0, disabled: true })), []);
  assert.deepEqual(codes(ui.slider({ min: 0, max: 1, value: 0 })), ["L008"]);
  assert.deepEqual(codes(ui.slider({ max: 1, value: 0, disabled: true })), ["L010"]);
  assert.deepEqual(codes(ui.slider({ min: 0, max: 1, value: 0, step: 0, disabled: true })), ["L005"]);
});

test("value outside min to max, and max at or under min, are mistakes", () => {
  assert.deepEqual(codes(ui.meter({ min: 0, max: 10, value: 10, tone: "good" })), []);
  assert.deepEqual(codes(ui.meter({ min: 0, max: 10, value: 11 })), ["L005"]);
  assert.deepEqual(codes(ui.meter({ min: 5, max: 5, value: 5 })), ["L005"]);
  assert.deepEqual(codes(ui.meter({ min: 0, max: 10 })), ["L010"]);
  assert.deepEqual(codes(ui.slider({ min: 0, max: 10, value: -1, disabled: true })), ["L005"]);
});

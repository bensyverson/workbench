// A render view's gestures, declared in its markup as attributes: which element is a Grip's handle, which sends on a
// click, which native input is bound, and which frame point an element lands at. Read from the parsed tree, so the
// render check (Node) and the shell (the page) read them by one rule.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseMarkup } from "../markup.js";
import { gesturesOf, gripDetail, sendDetail, bindDetail, inputValue, clampInput, framePoint, GESTURE_ATTRS } from "../gestures.js";

/** @param {string} text */
const read = (text) => { const r = parseMarkup(text); assert.ok(r.ok); return /** @type {{ gestures: any[], problems: Array<{ message: string }> }} */ (gesturesOf(r.nodes)); };

test("the attribute set is small and regular", () => {
  assert.deepEqual([...GESTURE_ATTRS], ["wb-grip", "wb-index", "wb-control", "wb-param", "wb-edit", "wb-field", "wb-value", "wb-at"]);
});

test("a Grip's handle names its Grip and, for an each Grip, its index", () => {
  const { gestures, problems } = read(`<svg><circle wb-grip="g" wb-at="1 2"/><circle wb-grip="h" wb-index="3"/></svg>`);
  assert.deepEqual(problems, []);
  assert.deepEqual(gestures.map((g) => [g.kind, g.grip, g.index, g.at]), [["grip", "g", 0, [1, 2]], ["grip", "h", 3, null]]);
});

test("an element that is no native input sends on a click: a Control's record, a param's value or an argument's", () => {
  const { gestures, problems } = read(`<div><button wb-control="c" wb-value='{"value":2}'>two</button><rect wb-param="p" wb-value="0.5"/><span wb-edit="arg.a" wb-value="[1,2]"/></div>`);
  assert.deepEqual(problems, []);
  assert.deepEqual(gestures.map((g) => [g.kind, g.event, g.name, g.value]), [["send", "wb-control", "c", { value: 2 }], ["send", "wb-param", "p", 0.5], ["send", "wb-edit", "arg.a", [1, 2]]]);
  assert.deepEqual(sendDetail(gestures[0], 12.5), { control: "c", value: { value: 2 }, phase: "commit", time: 12.5 });
  assert.deepEqual(sendDetail(gestures[1], 12.5), { param: "p", value: 0.5, phase: "commit" });
  assert.deepEqual(sendDetail(gestures[2], 12.5), { to: "arg.a", value: [1, 2], phase: "commit" });
});

test("a native input is bound: to a field of a Control's record (value by default), to a param or to an argument", () => {
  const { gestures, problems } = read(`<form><input type="range" wb-control="c"/><input type="checkbox" wb-control="d" wb-field="on" wb-value='{"key":"k"}'/><select wb-param="p"><option>a</option></select><textarea wb-edit="param.q"/></form>`);
  assert.deepEqual(problems, []);
  assert.deepEqual(gestures.map((g) => [g.kind, g.event, g.name, g.field, g.value]), [["bind", "wb-control", "c", "value", undefined], ["bind", "wb-control", "d", "on", { key: "k" }], ["bind", "wb-param", "p", null, undefined], ["bind", "wb-edit", "param.q", null, undefined]]);
  assert.deepEqual(bindDetail(gestures[0], 3, "preview", 7), { control: "c", value: { value: 3 }, phase: "preview", time: 7 });
  assert.deepEqual(bindDetail(gestures[1], true, "commit", 7), { control: "d", value: { key: "k", on: true }, phase: "commit", time: 7 });
  assert.deepEqual(bindDetail(gestures[2], "a", "commit", 7), { param: "p", value: "a", phase: "commit" });
  assert.deepEqual(bindDetail(gestures[3], "t", "preview", 7), { to: "param.q", value: "t", phase: "preview" });
});

test("a gesture attribute that cannot be read is a problem that says what to write", () => {
  const messages = (/** @type {string} */ text) => read(text).problems.map((p) => p.message).join("\n");
  assert.match(messages(`<a wb-control="c"/>`), /wb-value.*record/);
  assert.match(messages(`<a wb-control="c" wb-value="{nope"/>`), /wb-value.*JSON/);
  assert.match(messages(`<a wb-control="c" wb-value="3"/>`), /record.*object/);
  assert.match(messages(`<a wb-grip="g" wb-index="x"/>`), /wb-index.*whole number/);
  assert.match(messages(`<a wb-index="1"/>`), /wb-index.*wb-grip/);
  assert.match(messages(`<a wb-at="1"/>`), /wb-at.*two numbers/);
  assert.match(messages(`<a wb-grip="g" wb-control="c" wb-value="{}"/>`), /one of wb-grip, wb-control, wb-param, wb-edit/);
  assert.match(messages(`<input wb-param="p" wb-field="f"/>`), /wb-field.*wb-control/);
  assert.match(messages(`<a wb-field="f"/>`), /wb-field.*native input/);
  assert.match(messages(`<a wb-nope="1"/>`), /wb-nope is no gesture attribute.*wb-grip/);
  assert.match(messages(`<input wb-control="c" wb-value="[1]"/>`), /wb-value.*object/);
});

test("a native input's value is a number, a bool or a string by its type", () => {
  assert.equal(inputValue({ localName: "input", type: "range", value: "0.25" }), 0.25);
  assert.equal(inputValue({ localName: "input", type: "number", value: "7" }), 7);
  assert.equal(inputValue({ localName: "input", type: "checkbox", checked: true, value: "on" }), true);
  assert.equal(inputValue({ localName: "input", type: "text", value: "7" }), "7");
  assert.equal(inputValue({ localName: "select", value: "sine" }), "sine");
  assert.equal(inputValue({ localName: "textarea", value: "a\nb" }), "a\nb");
});

test("a Grip's event carries the pointer in the view's frame", () => {
  const { gestures } = read(`<circle wb-grip="g" wb-index="2"/>`);
  assert.deepEqual(gripDetail(gestures[0], [3, 4], "preview", true), { grip: "g", index: 2, at: [3, 4], phase: "preview", alt: true });
  // a cancel drops the drag and its preview, wherever the pointer is: no point
  assert.deepEqual(gripDetail(gestures[0], [3, 4], "cancel", false), { grip: "g", index: 2, phase: "cancel" });
});

test("the pointer lands in the frame by the box it is in, and a mirrored box is read back the other way", () => {
  const rect = { left: 100, top: 50, width: 400, height: 200 };
  const extent = { min: [0, -10], max: [200, 10] };
  assert.deepEqual(framePoint(rect, extent, [false, false], 100, 50), [0, -10]);
  assert.deepEqual(framePoint(rect, extent, [false, false], 500, 250), [200, 10]);
  assert.deepEqual(framePoint(rect, extent, [false, false], 300, 150), [100, 0]);
  assert.deepEqual(framePoint(rect, extent, [true, false], 200, 100), [150, -5]);
  assert.deepEqual(framePoint(rect, extent, [false, true], 200, 100), [50, 5]);
  assert.equal(framePoint({ left: 0, top: 0, width: 0, height: 10 }, extent, [false, false], 0, 0), null);
});

test("a number is clamped to the input's own min and max before it is sent: the host refuses one outside the Control's range, it does not clamp", () => {
  assert.equal(clampInput(7, { min: "0", max: "5" }), 5);
  assert.equal(clampInput(-2, { min: "0", max: "5" }), 0);
  assert.equal(clampInput(3, { min: "0", max: "5" }), 3);
  assert.equal(clampInput(9, { min: "", max: "" }), 9, "an input with no min or max has none to clamp to");
  assert.equal(clampInput("text", { min: "0", max: "5" }), "text");
  assert.equal(clampInput(true, { min: "0", max: "5" }), true);
});

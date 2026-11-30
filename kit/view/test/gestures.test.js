// A render view's gestures, declared in its markup as attributes: which element is a Grip's handle, which sends on a
// click, which native input is bound, and which frame point an element lands at. Read from the parsed tree, so the
// render check (Node) and the shell (the page) read them by one rule.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseMarkup } from "../markup.js";
import { gesturesOf, gripDetail, sendDetail, bindDetail, inputValue, normalizeAttrs, clampInput, framePoint, GESTURE_ATTRS } from "../gestures.js";
import { inputStates } from "../input-states.js";

/** @param {string} text */
const read = (text) => { const r = parseMarkup(text); assert.ok(r.ok); return /** @type {{ gestures: any[], problems: Array<{ message: string }> }} */ (gesturesOf(r.nodes)); };

test("the attribute set is small and regular", () => {
  assert.deepEqual([...GESTURE_ATTRS], ["wb-grip", "wb-index", "wb-control", "wb-param", "wb-edit", "wb-field", "wb-value", "wb-at", "wb-drag", "wb-point", "wb-phase", "wb-over", "wb-from"]);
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

// Issue wBZMvp, finding 1: the browser lower-cases an HTML attribute's name as it is set, so `WB-CONTROL` on a button
// is `wb-control` on the page and sends. The check, the patch and the shell read one normalized name.
test("a gesture attribute is read in any letter case, as the page holds it", () => {
  const { gestures, problems } = read(`<div><button WB-CONTROL="c" WB-VALUE='{"value":999}'>x</button><input type="number" Wb-Param="p"/><circle WB-GRIP="g" Wb-Index="2" WB-AT="1 2"/><input wb-control="c" WB-FIELD="on"/></div>`);
  assert.deepEqual(problems, []);
  assert.deepEqual(gestures.map((g) => [g.kind, g.event ?? g.grip, g.name ?? g.index, g.value ?? g.at]), [["send", "wb-control", "c", { value: 999 }], ["bind", "wb-param", "p", undefined], ["grip", "g", 2, [1, 2]], ["bind", "wb-control", "c", undefined]]);
  assert.equal(gestures[3].field, "on");
  assert.match(read(`<a WB-NOPE="1"/>`).problems[0].message, /wb-nope is no gesture attribute/, "an unknown one is refused in any case too");
});

test("an attribute written twice in two letter cases is refused: the page keeps one of them, and which is the browser's to say", () => {
  const messages = (/** @type {string} */ text) => read(text).problems.map((p) => p.message).join("\n");
  assert.match(messages(`<button wb-control="c" wb-value='{"value": 0.5}' WB-VALUE='{"value": 999}'>x</button>`), /wb-value and WB-VALUE are one attribute to the page/);
  assert.equal(read(`<button wb-control="c" wb-value='{"value": 0.5}' WB-VALUE='{"value": 999}'>x</button>`).gestures.length, 0, "nothing is read from an element whose attributes are ambiguous");
  assert.match(messages(`<input type="number" min="0" MIN="-5" wb-param="p"/>`), /min and MIN are one attribute/, "a native input's own attributes too: its min is what the shell clamps to");
  assert.equal(messages(`<svg><linearGradient gradientUnits="a" gradientunits="b"/></svg>`), "", "an SVG element's own attributes keep their case: two names there are two attributes");
});

test("normalizeAttrs gives the tree as the page holds it: gesture attributes in lower case, every other name as written", () => {
  const r = parseMarkup(`<svg viewBox="0 0 1 1"><rect WB-PARAM="p" Wb-Value="1" preserveAspectRatio="none"/>text</svg>`);
  assert.ok(r.ok);
  assert.deepEqual(normalizeAttrs(r.nodes), [{ tag: "svg", attrs: { viewBox: "0 0 1 1" }, children: [{ tag: "rect", attrs: { "wb-param": "p", "wb-value": "1", preserveAspectRatio: "none" }, children: [] }, "text"] }]);
});

// Findings 3 and 6, and the false refusals: what a bound input can send is read from the element as a browser reads
// it, and each state is sent through the shell's own inputValue and clampInput.
/** @param {string} text */
const states = (text) => { const r = parseMarkup(text); assert.ok(r.ok); return inputStates(/** @type {any} */ (r.nodes[0])); };
/** What the shell sends for each state a person can put the element in. @param {string} text @returns {any[]} */
const sent = (text) => states(text).states.map((el) => clampInput(inputValue(el), el));

test("a select can send each of its options a person can choose: its value attribute or its text, never a disabled one", () => {
  assert.deepEqual(sent(`<select value="a"><option value="a">A</option><option>  b
   text </option><option value="" disabled="disabled">choose</option><optgroup label="g"><option value="c">C</option></optgroup><optgroup disabled="disabled"><option value="d">D</option></optgroup></select>`), ["a", "b text", "c"]);
  assert.deepEqual(sent(`<select/>`), [], "a select with no option sends nothing");
});

// A person can leave a <select multiple> with nothing chosen (a second click with the modifier held), and its value
// is then "": a state the single select never has. Found by the review of 15c2e8a (local/w009-verify/states1.mjs, M1).
test("a select with multiple can also be left with nothing chosen, which sends the empty text", () => {
  assert.deepEqual(sent(`<select multiple="multiple"><option value="a">A</option><option value="b">B</option></select>`), ["a", "b", ""]);
  assert.deepEqual(sent(`<select MULTIPLE=""><option value="a">A</option></select>`), ["a", ""], "a boolean attribute, in any letter case");
  assert.deepEqual(sent(`<select multiple="multiple"><option value="">none</option><option value="a">A</option></select>`), ["", "a"], "said once when an option's value is empty too");
  // what must still hold: a single select never sends it, and one a person cannot change sends nothing
  assert.deepEqual(sent(`<select><option value="a">A</option><option value="b">B</option></select>`), ["a", "b"]);
  assert.deepEqual(sent(`<select multiple="multiple"/>`), [], "no option to choose or let go of");
  assert.deepEqual(sent(`<select multiple="multiple" disabled="disabled"><option value="a">A</option></select>`), []);
});

test("a radio sends its value (\"on\" with none), a checkbox both bools", () => {
  assert.deepEqual(sent(`<input type="radio" value="hard"/>`), ["hard"]);
  assert.deepEqual(sent(`<input type="radio"/>`), ["on"]);
  assert.deepEqual(sent(`<input type="checkbox"/>`), [true, false]);
  assert.deepEqual(sent(`<input TYPE="CHECKBOX"/>`), [true, false], "a type in any letter case");
});

test("a text input or a textarea sends any text up to its maxlength, as a browser reads it: empty, negative or not a number is no limit", () => {
  assert.deepEqual(sent(`<input type="text" maxlength="3"/>`), ["", "xxx"]);
  assert.deepEqual(sent(`<textarea maxLength="2"/>`), ["", "xx"], "an HTML attribute's name is read in any case");
  assert.deepEqual(sent(`<input maxlength=" 4"/>`), ["", "xxxx"]);
  assert.deepEqual(sent(`<input type="range " maxlength="1"/>`), ["", "x"], "a type a browser does not know is text");
  for (const none of [`<input type="text"/>`, `<input type="search" maxlength=""/>`, `<input type="text" maxlength="-1"/>`, `<textarea maxlength="abc"/>`]) {
    const [empty, long] = sent(none);
    assert.equal(empty, "");
    assert.ok(long.length > 1e6, `${none} has no limit`);
  }
});

test("a date, time or color input sends its own format, and no maxlength applies to it", () => {
  assert.deepEqual(sent(`<input type="date"/>`), ["", "275760-09-13"]);
  assert.deepEqual(sent(`<input type="color"/>`), ["#000000", "#ffffff"]);
  assert.equal(states(`<input type="datetime-local" maxlength="2"/>`).problem, null);
  assert.ok(sent(`<input type="datetime-local" maxlength="2"/>`).every((v) => v === "" || v.length > 2));
});

test("a number input sends any number a person types, held to its min and max by the shell's own clampInput", () => {
  const held = sent(`<input type="number" min="0" max="5"/>`);
  assert.ok(held.includes(0) && held.includes(5) && held.every((v) => v >= 0 && v <= 5), JSON.stringify(held));
  assert.ok(held.some((v) => !Number.isInteger(v)), "a person can type a number that is not whole");
  const open = sent(`<input type="number"/>`);
  assert.ok(open.includes(Number.MAX_VALUE) && open.includes(-Number.MAX_VALUE) && open.includes(0), "no min or max: any number, and 0 when emptied");
  const half = sent(`<input type="number" min="" max="1"/>`);
  assert.ok(half.includes(-Number.MAX_VALUE) && half.includes(1) && !half.some((v) => v > 1), "an empty min is none");
  // the shell reads min=" " as Number(" "), 0, and holds the number to it: what is sent is the shell's to say
  const blank = sent(`<input type="number" min=" " max="40"/>`);
  assert.ok(blank.every((v) => v >= 0 && v <= 40) && blank.includes(0) && blank.includes(40), JSON.stringify(blank));
});

test("a range input sends each step from its min to its max, as a browser holds it: 0 to 100 by 1 when it says none", () => {
  assert.deepEqual(sent(`<input type="range" min="0" max="1"/>`), [0, 1]);
  assert.deepEqual(sent(`<input type="range" min="0" max="1" step="0.25"/>`), [0, 0.25, 0.5, 0.75, 1]);
  const plain = sent(`<input type="range"/>`);
  assert.deepEqual([plain.length, plain[0], plain[100]], [101, 0, 100]);
  assert.deepEqual(sent(`<input type="range" min="abc" max="2"/>`), [0, 1, 2], "a min that is no number is the default, 0");
  const fine = sent(`<input type="range" min="0" max="1" step="0.01"/>`);
  assert.ok(fine.length === 101 && fine.includes(0.07) && fine.includes(0.3), "each step is the decimal a browser gives, not a float's sum");
  const any = sent(`<input type="range" min="0" max="1" step="any"/>`);
  assert.ok(any.includes(0) && any.includes(1) && any.some((v) => !Number.isInteger(v)));
  const wide = sent(`<input type="range" min="0" max="1000000"/>`);
  assert.ok(wide.length < 16 && wide.includes(0) && wide.includes(1) && wide.includes(1000000), "a long run of steps is sampled: its ends and its first step");
  assert.deepEqual(sent(`<input type="range" min="0" max="10" step="4"/>`), [0, 4, 8], "the last step at or under max");
});

test("an input no person changes, or whose value is the browser's own, cannot be judged; a disabled one sends nothing", () => {
  for (const type of ["hidden", "submit", "reset", "button", "image"]) {
    const r = states(`<input type="${type}" wb-control="c"/>`);
    assert.deepEqual(r.states, []);
    assert.match(r.problem?.message ?? "", new RegExp(`type="${type}".*never`));
  }
  assert.match(states(`<input type="file"/>`).problem?.message ?? "", /type="file".*path/);
  assert.match(states(`<input type="file"/>`).problem?.fix ?? "", /type="text"/);
  assert.deepEqual(states(`<input type="text" disabled="disabled"/>`), { states: [], problem: null });
});

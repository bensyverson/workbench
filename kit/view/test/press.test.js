// What a click sends, given what its press began on, with no DOM: elements are any objects. The case is a rack of
// items whose list the run changes while a person presses.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createPresses, passesTo } from "../press.js";

const A = {}, B = {};
const one = /** @type {any} */ ({ event: "wb-control", name: "take", value: { item: 1 } });
const two = /** @type {any} */ ({ event: "wb-control", name: "take", value: { item: 2 } });

test("a click on the element the press began on sends what that element would send at the press", () => {
  const p = createPresses();
  p.down(A, one);
  assert.equal(p.click(A, one, 1), one);
  p.down(A, one);
  assert.equal(p.click(A, two, 1), one, "the patch gave the element another item during the press");
  p.down(A, one);
  assert.equal(p.click(A, null, 1), one, "or took its attributes away");
});

test("a click for another element than the press began on, or after a press on nothing, sends nothing", () => {
  const p = createPresses();
  p.down(A, one);
  assert.equal(p.click(B, two, 1), null);
  p.down(null, null);
  assert.equal(p.click(B, two, 1), null);
  p.down(A, one);
  assert.equal(p.click(null, null, 1), null);
});

test("a click no pointer made (a key's, el.click()) sends what the element sends now, whatever was pressed", () => {
  const p = createPresses();
  assert.equal(p.click(A, one, 0), one);
  p.down(B, two);
  assert.equal(p.click(A, one, 0), one);
  assert.equal(p.click(B, one, 1), two, "and leaves the press in flight as it was");
});

test("a counted click with no press (none seen, one used, one cancelled) sends what the element sends now", () => {
  const p = createPresses();
  assert.equal(p.click(A, one, 1), one);
  p.down(B, two);
  p.click(B, two, 1);
  assert.equal(p.click(A, one, 1), one);
  p.down(B, two);
  p.cancel();
  assert.equal(p.click(A, one, 1), one);
});

// A click on a label's words: the browser then clicks the label's control too, so one thing a person does arrives twice
const box = { name: "the label's checkbox" };

test("a label click that sends drops the click the browser then makes on the label's control, and no later one", () => {
  const later = /** @type {Array<() => void>} */ ([]);
  const p = createPresses((fn) => later.push(fn));
  p.down(A, one);
  assert.equal(p.click(A, one, 1, "words", { control: box, bound: false }), one);
  assert.equal(p.click(A, one, 0, box), null);
  assert.equal(p.click(A, one, 0, box), one, "a key on the control after it");
  p.click(A, one, 1, "words", { control: box, bound: false });
  later.splice(0).forEach((fn) => fn());
  assert.equal(p.click(A, one, 0, box), one, "the browser made no such click");
});

test("a label click that nothing around the words sends leaves the control's click to send", () => {
  const p = createPresses(() => {});
  assert.equal(p.click(null, null, 1, "words", { control: box, bound: false }), null);
  assert.equal(p.click(A, one, 0, box), one);
});

test("a label click held back by its press (the item under it changed) drops the control's click too", () => {
  const p = createPresses(() => {});
  p.down(B, two);
  assert.equal(p.click(A, one, 1, "words", { control: box, bound: false }), null);
  assert.equal(p.click(A, one, 0, box), null);
});

test("the words of a bound checkbox's label stand for it: neither click sends, only the checkbox's own change", () => {
  const p = createPresses(() => {});
  p.down(A, one);
  assert.equal(p.click(A, one, 1, "words", { control: box, bound: true }), null);
  assert.equal(p.click(A, one, 0, box), null);
});

test("passesTo: the control a click is passed on to, from a label's words only", () => {
  const input = (/** @type {Record<string, unknown>} */ more = {}) => ({ localName: "input", type: "checkbox", contains: () => false, matches: () => false, ...more });
  const control = input();
  const label = { localName: "label", control };
  const at = (/** @type {any} */ hit) => ({ closest: () => hit });
  assert.equal(passesTo(at(label)), control);
  assert.equal(passesTo(at(null)), null, "no label around the target");
  assert.equal(passesTo(at(control)), null, "the control itself, or a link or a button in the label");
  assert.equal(passesTo(at({ localName: "label", control: null })), null);
  assert.equal(passesTo(at({ localName: "label", control: input({ matches: () => true }) })), null, "a disabled control gets no click");
});

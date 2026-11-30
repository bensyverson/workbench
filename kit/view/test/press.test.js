// What a click sends, given what its press began on, with no DOM: elements are any objects. The case is a rack of
// items whose list the run changes while a person presses.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createPresses } from "../press.js";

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

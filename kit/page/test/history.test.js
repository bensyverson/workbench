// The text's history (project/2026-11-27-controls-draft.md, requirement 8; build plan group 48): a release, an
// action's edits or an applied edit is one step; an undo gives the previous text, a redo the next, and a new edit after
// an undo drops the redo. An undo is an edit, not a rewind.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHistory } from "../index.js";

test("48. one step per release; undo and redo give the texts; a new edit after an undo drops the redo", () => {
  const h = createHistory("v0");
  assert.equal(h.text, "v0");
  assert.equal(h.canUndo, false);
  h.commit("v1");
  h.commit("v2");
  assert.equal(h.undo(), "v1");
  assert.equal(h.undo(), "v0");
  assert.equal(h.undo(), null, "nothing before the first text");
  assert.equal(h.redo(), "v1");
  assert.equal(h.canRedo, true);
  h.commit("v1b");
  assert.equal(h.canRedo, false, "a new edit after an undo drops the redo");
  assert.equal(h.redo(), null);
  assert.equal(h.undo(), "v1");
  h.commit("v1");
  assert.equal(h.text, "v1", "committing the same text is no step");
  assert.equal(h.undo(), "v0");
});

test("each step has an identity: undo and redo go back to it, and an equal text committed anew is another", () => {
  const h = createHistory("v0");
  const first = h.step;
  h.commit("v1");
  const one = h.step;
  assert.notEqual(one, first);
  h.commit("v1");
  assert.equal(h.step, one, "the same text is no step");
  h.undo();
  assert.equal(h.step, first);
  h.redo();
  assert.equal(h.step, one, "a redo is the same step");
  h.commit("v2");
  h.commit("v1");
  assert.equal(h.text, "v1");
  assert.notEqual(h.step, one, "an equal text is not the same step");
  const again = h.step;
  h.undo();
  h.undo();
  h.commit("v3");
  assert.ok(![first, one, again].includes(h.step), "a dropped redo's identity is not used again");
});

test("has says whether a step is still reachable: behind, in force or ahead", () => {
  const h = createHistory("v0");
  const first = h.step;
  h.commit("v1");
  const one = h.step;
  h.commit("v2");
  const two = h.step;
  h.undo();
  assert.deepEqual([first, one, two].map((s) => h.has(s)), [true, true, true], "behind, in force and ahead");
  h.commit("v3");
  assert.deepEqual([first, one, two, h.step].map((s) => h.has(s)), [true, true, false, true], "a dropped redo is gone");
  assert.equal(h.has(99), false);
});

test("the text a step would give is read without moving to it", () => {
  const h = createHistory("a");
  assert.deepEqual([h.previous, h.next], [null, null]);
  h.commit("b");
  assert.deepEqual([h.previous, h.next, h.text], ["a", null, "b"]);
  h.undo();
  assert.deepEqual([h.previous, h.next, h.text], [null, "b", "a"]);
});

test("a history saved is put back whole, and a step made after that is numbered past every one before", () => {
  const h = createHistory("a");
  h.commit("b");
  const was = h.save();
  h.commit("c");
  const c = h.step;
  h.load(was);
  assert.deepEqual([h.text, h.previous, h.next, h.has(c)], ["b", "a", null, false]);
  h.commit("d");
  assert.ok(h.step > c);
  h.load(was);
  assert.equal(h.text, "b", "what was saved is not moved by what was made since");
});

test("a step may hold a value beside its text: a new value over the same text is a step, and a text alone keeps the value", () => {
  const one = {}, two = {};
  const h = createHistory("a", one);
  assert.equal(h.held, one);
  h.commit("a", two);
  assert.deepEqual([h.text, h.held, h.previousHeld, h.canUndo], ["a", two, one, true]);
  h.commit("b");
  assert.equal(h.held, two, "a text alone keeps the value");
  h.commit("b", two);
  h.undo();
  assert.deepEqual([h.text, h.held, h.nextHeld], ["a", two, two]);
  h.undo();
  assert.deepEqual([h.text, h.held, h.previousHeld, h.nextHeld], ["a", one, null, two]);
});

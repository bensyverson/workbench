// A panel redrawn several times a second must not rewrite a label that has not changed. Writing textContent replaces
// the text node even with the same text, and Safari then makes no click of a press that began on the old node: a
// person could not press Resume (Ben, 2026-11-30, Safari 27.2).
import { test } from "node:test";
import assert from "node:assert/strict";
import { setText } from "../dom.js";

const label = (/** @type {string} */ text) => {
  let now = text;
  const el = { writes: 0, get textContent() { return now; }, set textContent(v) { el.writes++; now = String(v); } };
  return el;
};

test("setText writes nothing when the text is already there", () => {
  const el = label("Resume");
  setText(el, "Resume");
  assert.equal(el.writes, 0);
});

test("setText writes a changed text once", () => {
  const el = label("Resume");
  setText(el, "Pause");
  setText(el, "Pause");
  assert.equal(el.writes, 1);
  assert.equal(el.textContent, "Pause");
});

// @ts-nocheck: the events are plain objects, which stand for the DOM's.
// Whose a key is (main.js): the run's, unless the person types in a form field or works the host's scrubber, whose
// keys are the slider's. A key let go always reaches the run, so one pressed before the focus moved does not stick.
import { test } from "node:test";
import assert from "node:assert/strict";
import { forRun } from "../key-route.js";

const on = (type, tagName, attrs = {}) => ({ type, code: "ArrowLeft", target: { tagName, id: attrs.id ?? "", getAttribute: (n) => attrs[n] ?? null } });
const scrubber = { id: "scrub", type: "range" };

test("a key pressed on the scrubber is the host's", () => {
  assert.equal(forRun(on("keydown", "INPUT", scrubber)), false);
});

test("a key let go on the scrubber reaches the run", () => {
  assert.equal(forRun(on("keyup", "INPUT", scrubber)), true);
});

test("another slider, a button and the page pass keys to the run", () => {
  for (const type of ["keydown", "keyup"]) {
    assert.equal(forRun(on(type, "INPUT", { type: "range" })), true);
    assert.equal(forRun(on(type, "BUTTON")), true);
    assert.equal(forRun(on(type, "BODY")), true);
  }
});

test("a text field, a menu and a text area keep their keys", () => {
  for (const e of [on("keydown", "INPUT", { type: "text" }), on("keydown", "INPUT"), on("keyup", "SELECT"), on("keydown", "TEXTAREA")]) assert.equal(forRun(e), false);
});

// @ts-nocheck: the events are plain objects, which stand for the DOM's.
// Whose a key is (main.js): the run's, unless the person types in a form field or moves the host's scrubber, whose
// moving keys are the slider's. A key let go always reaches the run, so one pressed before the focus moved does not stick.
import { test } from "node:test";
import assert from "node:assert/strict";
import { forRun, runsDefault } from "../key-route.js";

const on = (type, tagName, attrs = {}, code = "ArrowLeft") => ({ type, code, target: { tagName, id: attrs.id ?? "", getAttribute: (n) => attrs[n] ?? null } });
const scrubber = { id: "scrub", type: "range" };

test("a key that moves the scrubber, pressed there, is the host's", () => {
  for (const code of ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"]) assert.equal(forRun(on("keydown", "INPUT", scrubber, code)), false, code);
});

// the scrubber keeps the focus after a drag, so a key that does not move it would otherwise reach nothing
test("any other key pressed on the scrubber reaches the run", () => {
  for (const code of ["KeyA", "Space", "Digit1", "Enter", "ShiftLeft"]) assert.equal(forRun(on("keydown", "INPUT", scrubber, code)), true, code);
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

// the request panel: Space or Enter on its buttons and its steps is theirs, though they are no form field
test("a key pressed inside what keeps its own keys is not the run's; one let go there still reaches it", () => {
  const inside = (type, tagName) => ({ ...on(type, tagName, {}, "Space"), target: { tagName, id: "", getAttribute: () => null, closest: (s) => (s === "[data-own-keys]" ? {} : null) } });
  for (const tag of ["BUTTON", "SUMMARY", "TEXTAREA", "DIV"]) assert.equal(forRun(inside("keydown", tag)), false, tag);
  assert.equal(forRun(inside("keyup", "BUTTON")), true);
  // a key held while the person clicks into the text box is let go there: kept from the run, it would stay held
  assert.equal(forRun(inside("keyup", "TEXTAREA")), true);
  const outside = { ...on("keydown", "BUTTON"), target: { tagName: "BUTTON", id: "", getAttribute: () => null, closest: () => null } };
  assert.equal(forRun(outside), true);
});

test("a text field, a menu and a text area keep the keys pressed in them", () => {
  for (const e of [on("keydown", "INPUT", { type: "text" }), on("keydown", "INPUT"), on("keydown", "SELECT"), on("keydown", "TEXTAREA")]) assert.equal(forRun(e), false);
});

// a key held while the focus moves into a field is let go there
test("a key let go in any field reaches the run", () => {
  for (const [tag, attrs] of [["INPUT", { type: "text" }], ["INPUT", { type: "checkbox" }], ["INPUT", {}], ["SELECT", {}], ["TEXTAREA", {}]]) assert.equal(forRun(on("keyup", tag, attrs)), true, tag);
});

// a checkbox or a button acts when Space is let go, which a run that took the release must not prevent
test("the run may prevent a key's default only where it would have taken the press", () => {
  const up = (tagName, attrs, code) => runsDefault(on("keyup", tagName, attrs, code));
  assert.equal(up("INPUT", { type: "checkbox" }, "Space"), false);
  assert.equal(up("TEXTAREA", {}, "Space"), false);
  assert.equal(up("INPUT", scrubber, "ArrowLeft"), false);
  assert.equal(up("INPUT", scrubber, "Space"), true);
  assert.equal(up("INPUT", { type: "range" }, "ArrowLeft"), true);
  assert.equal(up("BUTTON", {}, "Space"), true);
  assert.equal(runsDefault({ type: "keyup", code: "Space", target: { tagName: "BUTTON", id: "", getAttribute: () => null, closest: () => ({}) } }), false);
});

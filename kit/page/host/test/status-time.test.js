// The status line's time (leaf 3epoOL): seconds with a display's clock, a count of inputs with none (T moves a
// millisecond per input there, so it is never seconds).
import { test } from "node:test";
import assert from "node:assert/strict";
import { timeLabel, statusText } from "../status-time.js";

test("a display run shows T in seconds", () => {
  assert.equal(timeLabel({ clock: "display", seconds: 1.234 }), "T 1.23 s");
  assert.equal(timeLabel({ clock: "display", seconds: 0 }), "T 0.00 s");
});

test("a run with no clock counts inputs, plainly, with no seconds", () => {
  assert.equal(timeLabel({ clock: "none", seconds: 0 }), "after 0 inputs");
  assert.equal(timeLabel({ clock: "none", seconds: 0.001 }), "after 1 input");
  assert.equal(timeLabel({ clock: "none", seconds: 0.003 }), "after 3 inputs");
  assert.doesNotMatch(timeLabel({ clock: "none", seconds: 0.003 }), /\bs\b/);
});

test("the status line says a run is paused, and that an input waits for Resume", () => {
  const status = { clock: "display", seconds: 1.5, paused: false };
  assert.equal(statusText(status, false), "T 1.50 s");
  assert.equal(statusText({ ...status, paused: true }, false), "T 1.50 s (paused)");
  assert.equal(statusText({ ...status, paused: true }, true), "T 1.50 s (paused: an input waits for Resume)");
});

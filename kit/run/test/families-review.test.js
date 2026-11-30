// Probes from the review of a006144 (port families wired and run) that were filed, not fixed. Each is skipped with
// what is wrong.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { defineRuntime } from "../../define/index.js";
import { board } from "../../define/fixtures/families.js";
import { composedFrom } from "./helpers.js";

// A part's key is its record in canonical form, which sorts a by-name slot's keys, so a rebuild that only reorders
// declarations is "the same build": the run keeps the compiled record, and a declared output (and the members'
// order) stays as it was, while run.composed holds the new record, from which a fresh run reads another value.
test("a rebuild that reorders declarations leaves a declared output as the record in force says", { skip: "review a006144 finding 4: the same-key path of a rebuild keeps the compiled declared values; needs a decision on whether order is part of a build's identity" }, () => {
  const Board = board();
  const runtimes = [defineRuntime(Board, { clock: () => ({ tick: 1 / 4 }), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { in: { stomp: 8, reset: 1 } } })];
  const make = (/** @type {string[]} */ names) => names.reduce((b, n) => /** @type {any} */ (b).pedal(n, { travel: 1 }), /** @type {any} */ (Board("feet")));
  const composed = composedFrom(workbench("w").part(make(["a", "b"])).show("state"));
  const run = createRun(composed, { runtimes });
  run.input({ kind: "rebuild", part: "feet", T: 0.25, record: make(["b", "a"]).build() });
  run.runUntil(0.5);
  assert.deepEqual(run.output("feet", "names"), createRun(run.composed, { runtimes }).output("feet", "names"));
});

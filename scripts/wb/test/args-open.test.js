// Open findings of the review of wb's new verbs, kept as skipped probes until their leaves are done.

import { test } from "node:test";
import assert from "node:assert/strict";
import { asked } from "../args.js";
import { helpFor } from "../../../kit/wb/topics.js";

test("a second --state is not silently dropped: every part named is read, and a bare one asks for all", () => {
  const state = (/** @type {string[]} */ ...flags) => /** @type {any} */ (asked(["run", "duo.js", ...flags])).run.state;
  assert.deepEqual(state("--state=seq", "--state=lead"), ["seq", "lead"]);
  assert.equal(state("--state=seq", "--state", "--state=lead"), true);
});

test("help knows each code the kit prints", { skip: "oXbX71: R, T, V, W011 and LOAD have no help, and the codes topic calls R, T and V a Grammar's own" }, () => {
  for (const code of ["R001", "T001", "V001", "W011", "LOAD"]) assert.notEqual(helpFor(code), null, code);
});

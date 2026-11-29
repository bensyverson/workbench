// kit/run's check of one page Control's input with no run and no log (control-input.js's controlInputProblem), which
// a judge asks before sending (kit/page's controlProblem).
import { test } from "node:test";
import assert from "node:assert/strict";
import { controlInputProblem, RunError } from "../index.js";

// issue 04M7fS: a mutation that passed a record for a Control whose seam cannot be read survived the suite.
test("controlInputProblem refuses every record for a Control whose seam cannot be read: none is passed unjudged", () => {
  for (const control of [{ seam: "Event<{ value: " }, { seam: 7 }, {}, null]) {
    const said = controlInputProblem("gain", /** @type {any} */ (control), { value: 0.5 }, () => "3/4");
    assert.ok(said instanceof RunError, JSON.stringify(control));
    assert.deepEqual(said.diagnostics.map((d) => d.code), ["N012"]);
    assert.match(said.diagnostics[0].message, /a control input at 3\/4 to page\.out\.gain: the Control's seam is unreadable \(.+\), so the record cannot be judged/);
  }
  // what must still work: a seam that reads judges the record
  assert.equal(controlInputProblem("gain", { seam: "Event<{ value: f64 }>" }, { value: 0.5 }, () => "3/4"), null);
  assert.ok(controlInputProblem("gain", { seam: "Event<{ value: f64 }>" }, { value: "loud" }, () => "3/4") instanceof RunError);
});

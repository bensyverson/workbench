// @ts-nocheck: the stubs stand in for the page's own closures.
// The declared range of the records the run cannot judge (issue lLKfZP): a keyed Control's instance has its own min
// and max, from its part's record, and a part-local Control never becomes a page input, so kit/page checks both with
// the run's own check (kit/run's controlRangeProblem) and refuses with the run's own code, N012, before anything is logged.
// And a device adapter, which computes its value, keeps it inside the range it scales to. The FM synth's knobs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createControls } from "../controls.js";
import { midiRecords, gamepadRecords } from "../devices.js";
import { RunError, controlRangeProblem } from "../../run/index.js";

function desk() {
  const logged = [], previews = [];
  const ui = {
    controls: {
      ratio: { kind: "number", keyed: true, input: "ratio", decl: { kind: "number", min: 0, max: 16, value: 1 } },
      gain: { kind: "number", local: true, decl: { kind: "number", min: 0, max: 2, value: 1, to: "param.gain" } },
      label: { kind: "text", local: true, decl: { kind: "text", max: 3, to: "arg.s.label" } },
    },
  };
  const c = createControls({
    composed: { parts: [{ name: "page", dialect: "page" }, { name: "s", dialect: "synth" }] },
    controls: { ratio: { kind: "number", keyed: true, records: "state", decl: ui.controls.ratio.decl } },
    uiOfPart: (part) => (part === "s" ? ui : null),
    compiledOf: () => ({ instances: { ratio: [{ key: "a", value: 2, to: "arg.s.a" }, { key: "b", value: 3, max: 32, to: "arg.s.b" }] } }),
    writeProblem: () => null,
    preview: (part, to, value, what, how = "log") => { previews.push({ part, to, value, how }); return true; },
    logInput: (e, event) => logged.push({ e, event }),
    report: () => {},
    now: () => "0",
  });
  return { c, logged, previews };
}
/** The N012 a change was refused with, or null when it was taken. */
const refusal = (fn) => { try { fn(); return null; } catch (e) { assert.ok(e instanceof RunError, String(e)); assert.equal(e.diagnostics[0].code, "N012"); return e.diagnostics[0].message; } };

test("a keyed Control's record is checked against its own instance's range: refused with N012 before it is logged", () => {
  const { c, logged, previews } = desk();
  assert.match(refusal(() => c.control("ratio", { key: "a", value: 20 })), /ratio \[a\].*above the maximum 16/);
  assert.match(refusal(() => c.control("ratio", { key: "a", value: -1 }, { phase: "preview" })), /below the minimum 0/);
  assert.match(refusal(() => c.control("ratio", { key: "b", value: 33 })), /above the maximum 32/);
  assert.deepEqual([logged, previews], [[], []]);
});

test("a keyed Control's record inside its instance's range is taken: the boundaries, and an instance's own wider max", () => {
  const { c, logged } = desk();
  assert.equal(refusal(() => c.control("ratio", { key: "a", value: 16 })), null, "exactly max");
  assert.equal(refusal(() => c.control("ratio", { key: "a", value: 0 })), null, "exactly min");
  assert.equal(refusal(() => c.control("ratio", { key: "b", value: 20 })), null, "instance b's max is 32, over the declaration's 16");
  assert.deepEqual(logged.map((l) => l.e.value), [{ key: "a", value: 16 }, { key: "a", value: 0 }, { key: "b", value: 20 }]);
});

test("a part-local Control's record is checked against its declaration, a preview and a commit alike", () => {
  const { c, previews } = desk();
  assert.match(refusal(() => c.control("s.gain", { value: 2.5 })), /s\.gain.*above the maximum 2/);
  assert.match(refusal(() => c.control("s.gain", { value: -0.1 }, { phase: "preview" })), /below the minimum 0/);
  assert.match(refusal(() => c.control("s.label", { value: "abcd" })), /4 characters/);
  c.flush();
  assert.deepEqual(previews, []);
  assert.deepEqual(c.control("s.gain", { value: 2 }), { part: "s", to: "param.gain", value: 2 });
  assert.deepEqual(c.control("s.gain", { value: 0 }), { part: "s", to: "param.gain", value: 0 });
  assert.deepEqual(c.control("s.label", { value: "a😀é" }), { part: "s", to: "arg.s.label", value: "a😀é" }, "three code points fit max 3");
});

test("a device's value stays inside the range it scales to: a log knob's top is its max, not an ulp over", () => {
  const knob = { kind: "number", min: 0.1, max: 1.7, curve: "log", midi: { cc: 74 }, gamepad: { axis: 0 } };
  assert.ok(knob.min * (knob.max / knob.min) ** 1 > knob.max, "the curve's own arithmetic overshoots here");
  for (const [records, what] of [[midiRecords(knob, [0xb0, 74, 127]), "MIDI top"], [gamepadRecords(knob, { axes: [1] }, null), "axis top"], [midiRecords(knob, [0xb0, 74, 0]), "MIDI bottom"], [gamepadRecords(knob, { axes: [-1] }, null), "axis bottom"]]) {
    assert.equal(records.length, 1, what);
    assert.equal(controlRangeProblem(knob, records[0]), null, `${what}: ${records[0].value}`);
  }
  assert.equal(midiRecords(knob, [0xb0, 74, 127])[0].value, 1.7);
  assert.equal(midiRecords(knob, [0xb0, 74, 0])[0].value, 0.1);
  // every CC of a linear and a log knob is a record its own Control takes
  for (const d of [{ kind: "number", min: -3, max: 7.3, midi: { cc: 1 } }, { kind: "number", min: 20, max: 20000, curve: "log", midi: { cc: 1 } }]) {
    for (let v = 0; v <= 127; v++) assert.equal(controlRangeProblem(d, midiRecords(d, [0xb0, 1, v])[0]), null, `${d.min}..${d.max} cc ${v}`);
  }
});

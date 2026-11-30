// @ts-nocheck: declarations are plain data, which TypeScript cannot follow here.
// The `record` Control kind (project/2026-11-30-view-drag-draft.md, "Revised draft"): the Control's record is the
// Event input's own, whatever its fields. The Dialect here is a lab's sample rack, not a game and no founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineUI, exact, name, DefinitionError, CONTROL_KINDS } from "../index.js";

const SEAM = "Event<{ vial: f64, to: point2@rack, how: 'try' | 'keep' = 'keep' }>";

const rack = () => {
  const dialect = defineDialect({
    name: "rack", numberType: "f64", text: () => "", spaces: {},
    objects: { Params: { label: "the params ($)", members: {} }, In: { label: "the inputs (inp)", members: {} } }, globals: { $: "Params", inp: "In" },
    inputs: { object: "In", name: "inp" },
    targets: { js: { accepts: "*", compare: exact() } }, slots: {}, params: { object: "Params", name: "$" },
    environment: () => ({ objects: { Params: { members: {} } } }),
    state: { n: "f64" },
    frames: { rack: { dims: 2, note: "slots" } },
    ports: { in: { place: { seam: SEAM, note: "a vial put somewhere" }, level: { seam: "f64", default: 0 } }, out: {} },
  });
  return defineGrammar(dialect, { root: "rack", constructs: { rack: { opens: [name()], slots: {} } } });
};

/** @param {unknown} decl */
function refused(decl) {
  try { defineUI(rack(), decl); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    assert.ok(e.diagnostics.every((d) => d.tip.length > 0), "every diagnostic has a tip");
    return e.diagnostics;
  }
}

test("a record Control's seam is its input's own record, as the Dialect declares it", () => {
  assert.ok(CONTROL_KINDS.includes("record"));
  const ui = defineUI(rack(), { controls: { place: { kind: "record", label: "Place a vial", note: "a vial moves" } } });
  const c = ui.controls.place;
  assert.equal(c.kind, "record");
  assert.equal(c.seam, "Event<{ vial: f64, to: point2@rack, how: 'try' | 'keep' = 'keep' }>");
  assert.equal(c.records, "delta", "carried in order, never folded");
  assert.equal(c.input, "place");
  assert.equal(c.local, false);
  assert.equal(c.keyed, false);
});

test("a record Control takes perFrame and latency", () => {
  const ui = defineUI(rack(), { controls: { place: { kind: "record", perFrame: 8, latency: "direct" } } });
  assert.equal(ui.controls.place.perFrame, 8);
  assert.equal(ui.controls.place.latency, "direct");
});

test("U017: a record Control takes no value, keys, gamepad, midi, each or to", () => {
  for (const [key, value] of [["value", 1], ["keys", ["KeyA"]], ["gamepad", { axis: 0 }], ["midi", { cc: 1 }], ["each", () => []], ["to", "param.x"]]) {
    const ds = refused({ controls: { place: { kind: "record", [key]: value } } });
    assert.deepEqual(ds.map((d) => d.code), ["U017"], key);
    assert.match(ds[0].message, new RegExp(`no key '${key}'`), key);
  }
});

test("U015: a record Control needs an Event input of its name", () => {
  const none = refused({ controls: { plce: { kind: "record" } } });
  assert.deepEqual(none.map((d) => d.code), ["U015"]);
  assert.match(none[0].message, /Did you mean 'place'\?/);
  assert.doesNotMatch(none[0].tip, /to:/, "a record Control cannot be part-local");
  const value = refused({ controls: { level: { kind: "record" } } });
  assert.deepEqual(value.map((d) => d.code), ["U015"]);
});

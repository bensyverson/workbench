// Names a Dialect's seams may not take (they would be dropped or unreadable), and point1, the 1-D position, against
// the state it reads. A thermometer and a pixel plane.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, exact, vector, struct, name, lambda } from "../index.js";

/** A small Dialect with the given ports and frames. @param {Record<string, any>} ports @param {Record<string, any>} [frames] */
function tiny(ports, frames = { px: { dims: 2, note: "pixels" } }) {
  const d = defineDialect(/** @type {any} */ ({
    name: "names", numberType: "f64", text: () => "",
    types: { v2: vector(2, "f64") },
    spaces: { s: { pure: true } },
    objects: { In: { label: "the inputs (inp)", members: {} } },
    globals: { inp: "In" },
    targets: { js: { accepts: "*", compare: exact() } },
    slots: { k: { params: [], returns: "f64", space: "s" } },
    state: { t: "f64", at: "v2", here: struct({ at: "v2" }) },
    frames, ports, inputs: { object: "In", name: "inp" },
  }));
  return defineGrammar(d, { root: "names", constructs: { names: { opens: [name()], slots: { k: { kind: "decl", args: [lambda("k")] } } } } });
}
const ev = (/** @type {string} */ seam) => ({ seam, note: "n" });
const out = (/** @type {string} */ seam, from = "at") => ({ seam, from, note: "n" });
/** @param {() => unknown} f */
const refused = (f) => { try { f(); return []; } catch (e) { return /** @type {any} */ (e).diagnostics?.map((/** @type {any} */ d) => d.code) ?? [String(e)]; } };

test("a record field or a frame named __proto__ is refused, not silently dropped", () => {
  const bad = (/** @type {string} */ seam) => refused(() => tiny({ out: { e: ev(seam) } }));
  assert.deepEqual(bad("Event<{ __proto__: point2@px }>"), ["D025"]);
  assert.deepEqual(bad("Event<{ at: point2@__proto__ }>"), ["D025"]);
  assert.deepEqual(refused(() => tiny({}, { ["__proto__"]: { dims: 2, note: "n" } })), ["D030"]);
  assert.deepEqual(bad("Event<{ at: point2@px }>"), [], "ordinary names still pass");
});

test("a port or a frame named then is refused (its handle could never be read)", () => {
  assert.deepEqual(refused(() => tiny({ out: { then: out("point2@px") } })), ["D024"]);
  assert.deepEqual(refused(() => tiny({ in: { then: { seam: "point2@px", note: "n", required: true } } })), ["D024"]);
  assert.deepEqual(refused(() => tiny({}, { then: { dims: 2, note: "n" } })), ["D030"]);
  assert.deepEqual(refused(() => tiny({ out: { thenx: out("point2@px") } })), []);
});

test("point1 pairs with a plain f64 state and reads as a number; a frame of other dims is D025, a v2 state D027", () => {
  const c = { c: { dims: 1, note: "degrees" } };
  assert.ok(tiny({ out: { p: out("point1@c", "t") } }, c)("a"));
  assert.deepEqual(refused(() => tiny({ out: { p: out("point1@c") } }, c)), ["D027"], "a v2 state is not a 1-D position");
  assert.deepEqual(refused(() => tiny({ out: { p: out("point1@px", "t") } })), ["D025"], "a 2-dim frame is not a 1-D position's");
  assert.deepEqual(refused(() => tiny({ out: { p: out("point2@c") } }, c)), ["D025"]);
});

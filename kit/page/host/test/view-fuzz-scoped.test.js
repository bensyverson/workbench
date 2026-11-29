// @ts-nocheck: the fixture Grammar is built at run time.
// A Control with an Event input and `to` is the part's own, so the composed page names it `<part>.<control>` and a
// preset wires page.out.<part>.<control>: the fuzzer counts that wire as taking it, as it counts page.out.<control>
// for a shared one (a blind render leg saw "no wire takes it from the page" for a Control that was wired).
import { test } from "node:test";
import assert from "node:assert/strict";
import { tiny } from "../../../run/test/helpers.js";
import { defineUI } from "../../../define/index.js";
import { examplePreset } from "../../index.js";
import { interactionKinds } from "../view-fuzz.js";

/** One part with the Control `controls` declares on its `volume` Event input, composed by the preset. @param {Record<string, any>} volume */
function loadedWith(volume, views = true) {
  const W = tiny("p", { state: { volume: "f64" }, inputs: false, ports: { out: {}, in: { volume: { seam: "Event<{ value: f64 }>", note: "n" } } } }, {
    clock: () => ({ tick: 1 / 4 }), events: { in: { volume: 8 } }, init: () => ({ volume: 0 }), step: (s) => s,
  });
  const ui = defineUI(W.grammar, { controls: { volume }, ...(views ? { views: { face: { element: "p-face", module: "./face.js" } } } : {}) });
  const composed = examplePreset("p", () => W.grammar("hero"), {}, { ui }).composition.build({ runtimes: [W.runtime], packages: [{ name: "p", dialect: W.dialect, ui }] });
  const dialect = composed.parts.find((x) => x.name === "hero").dialect;
  return { composed, packages: [{ name: dialect, loaded: { ui } }] };
}

test("a Control with an input and a `to` is fuzzed: the preset wired it as page.out.<part>.<control>", () => {
  const k = interactionKinds(loadedWith({ kind: "number", min: 0, max: 1, value: 0, to: "param.gain" }));
  assert.deepEqual(k.skipped, []);
  assert.deepEqual(k.fuzzed, ["hero wb-control volume (number)"]);
});

test("a shared Control (no `to`) is still fuzzed by its page.out.<control> wire", () => {
  const k = interactionKinds(loadedWith({ kind: "number", min: 0, max: 1, value: 0 }));
  assert.deepEqual(k.skipped, []);
  assert.deepEqual(k.fuzzed, ["hero wb-control volume (number)"]);
});

test("a Control no wire takes is still skipped, scoped or shared", () => {
  for (const volume of [{ kind: "number", min: 0, max: 1, value: 0, to: "param.gain" }, { kind: "number", min: 0, max: 1, value: 0 }]) {
    const loaded = loadedWith(volume);
    // the record says what a view may play (viewControls): null is declared and carried by no wire
    const k = interactionKinds({ ...loaded, composed: { ...loaded.composed, viewControls: { "hero.view.face": { volume: null } } } });
    assert.deepEqual(k.fuzzed, []);
    assert.match(k.skipped[0], /no wire takes it from the page/);
  }
});

test("a Control of a part that declares no view is skipped, and the reason says so", () => {
  const k = interactionKinds(loadedWith({ kind: "number", min: 0, max: 1, value: 0 }, false));
  assert.deepEqual(k.fuzzed, []);
  assert.match(k.skipped[0], /declares no view/);
});

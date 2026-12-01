// @ts-nocheck: the seams are stand-ins.
// A part-local Control's preview waits for the next frame; when the run moves under it (a scrub, a new text) it is
// forgotten, so it is not logged where the run now stands, which would discard the later history (issue GNonB7).
import { test } from "node:test";
import assert from "node:assert/strict";
import { createControls } from "../controls.js";

test("drop forgets the previews waiting for their frame", () => {
  const shown = [];
  const desk = createControls({
    composed: { parts: [{ name: "p", dialect: "kiln" }] }, controls: {},
    uiOfPart: () => ({ controls: { heat: { local: true, kind: "number", seam: "Event<{ value: f64 }>", decl: { to: "param.heat" } } } }),
    compiledOf: () => null, writeProblem: () => null, preview: (part, to, value) => { shown.push(value); return true; },
    logInput: () => {}, report: () => {}, now: () => "0",
  });
  desk.control("p.heat", { value: 3 }, { phase: "preview" });
  desk.drop();
  desk.flush();
  assert.deepEqual(shown, []);
  desk.control("p.heat", { value: 4 }, { phase: "preview" });
  desk.flush();
  assert.deepEqual(shown, [4]);
});

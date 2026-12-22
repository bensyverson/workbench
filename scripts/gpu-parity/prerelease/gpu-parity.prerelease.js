// The GPU parity check at full size, through sleepy: swirl at 150 and 74 pixels over its param sets, GLSL within the kit's
// figure of the IR interpreter, and the planted faults. Skips with a message where sleepy (or its WebGL2 with float readback,
// or a `wb` to build) is not available. Needs the sandbox off.
import { test } from "node:test";
import assert from "node:assert/strict";
import { CASES, FAULTS } from "../cases.js";
import { compareReadback, draw, findWb, jobOf, outsideFigure, probe, readbackBytes, rendererLine, runCases, programOf } from "../lib.js";

const p = probe();
const skip = p.ok ? false : `GPU parity skipped: ${p.why}`;
if (!p.ok) console.log(skip);
const wb = p.ok ? findWb() : "";

test("every recorded case (noise, lens, every fields sketch; the warp's stress case at its override): the GPU is within the kit's figure of the interpreter over every param set, alpha exactly 1", { skip }, (t) => {
  assert.ok(p.ok);
  const { results } = runCases(wb, p.sleepy, CASES);
  for (const r of results) {
    assert.ok(r.ok, `${r.case.name}:\n${r.text}`);
    t.diagnostic(`${r.case.name}: ${r.text.split("\n")[0]}`);
  }
  t.diagnostic(rendererLine(p.renderer));
});

test("every planted fault is caught, except the ones with a recorded reason, and the unplanted control passes", { skip }, (t) => {
  assert.ok(p.ok);
  const c = CASES[CASES.length - 1];
  const shader = programOf(wb, c);
  const planted = [{ id: "control", glsl: shader.glsl }, ...FAULTS.map((f) => ({ id: f.id, glsl: f.plant(shader.glsl) }))];
  const drawn = draw(p.sleepy, planted.map((x) => jobOf(shader, x.glsl)));
  const outcome = planted.map((x, i) => {
    const d = drawn.jobs[i];
    return { id: x.id, error: d.error, ok: d.error ? false : !outsideFigure(compareReadback(wb, c, readbackBytes(d.sets))) };
  });
  assert.deepEqual(outcome.filter((o) => o.error).map((o) => `${o.id}: ${o.error}`), [], "every planted shader compiled");
  assert.equal(outcome[0].ok, true, "the unplanted shader is within the figure");
  const rows = FAULTS.map((f, i) => ({ f, caught: !outcome[i + 1].ok }));
  assert.deepEqual(rows.filter((r) => !r.caught && !r.f.escapes).map((r) => r.f.id), [], "no unexplained escape");
  assert.deepEqual(rows.filter((r) => r.caught && r.f.escapes).map((r) => r.f.id), [], "no escape claimed for a fault that was caught");
  t.diagnostic(`${rows.filter((r) => r.caught).length} of ${rows.length} caught; escaped: ${rows.filter((r) => !r.caught).map((r) => r.f.id).join(", ")}`);
});

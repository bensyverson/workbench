// The checker's own paraxial tracer, checked against what the two patents publish (focal length 100) and against
// lenses whose focal lengths have closed forms, so a leg's reported EFL and BFL are judged by a tracer that is right.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { trace, semiDiameters, PUBLISHED_TOLERANCE } from "../checker/paraxial.js";

const data = (/** @type {string} */ f) => JSON.parse(readFileSync(new URL(`../data/${f}`, import.meta.url), "utf8"));
const glasses = data("glasses.json").glasses;

test("a thin-ish biconvex singlet: EFL and BFL match the thick-lens formula", () => {
  // R1 = 50, R2 = -50, t = 5, n = 1.5: 1/f = (n-1)(1/R1 - 1/R2 + (n-1)t/(n R1 R2))
  const n = 1.5, R1 = 50, R2 = -50, t = 5;
  const power = (n - 1) * (1 / R1 - 1 / R2 + ((n - 1) * t) / (n * R1 * R2));
  const f = 1 / power;
  const bfl = f * (1 - ((n - 1) * t) / (n * R1));
  const r = trace([{ radius: R1, thickness: t, n }, { radius: R2, thickness: null, n: 1 }]);
  assert.ok(Math.abs(r.efl - f) < 1e-9, `${r.efl} vs ${f}`);
  assert.ok(Math.abs(r.bfl - bfl) < 1e-9, `${r.bfl} vs ${bfl}`);
});

test("a flat surface and a stop add no power", () => {
  const r = trace([{ radius: 100, thickness: 2, n: 1.5 }, { radius: null, thickness: 10, n: 1 }, { radius: null, thickness: null, n: 1 }]);
  assert.ok(Math.abs(r.efl - 200) < 1e-9, String(r.efl));
});

test("a negative lens has a negative EFL", () => {
  const r = trace([{ radius: -50, thickness: 2, n: 1.5 }, { radius: 50, thickness: null, n: 1 }]);
  assert.ok(r.efl < 0);
});

for (const file of ["double-gauss.json", "sonnar.json"]) {
  test(`${file}: the traced EFL is the patent's published focal length, within ${PUBLISHED_TOLERANCE * 100}%`, () => {
    const p = data(file);
    const r = trace(p.surfaces.map((/** @type {any} */ s) => ({ radius: s.radius, thickness: s.thickness, n: s.glass === "air" ? 1 : glasses[s.glass].nd })));
    assert.ok(Math.abs(r.efl - p.focalLength) / p.focalLength < PUBLISHED_TOLERANCE, `${file}: EFL ${r.efl}, published ${p.focalLength}`);
    assert.ok(r.bfl > 0 && r.bfl < p.focalLength, `${file}: BFL ${r.bfl}`);
  });

  test(`${file}: every glass is in glasses.json, and the semi-diameters are the derived ones`, () => {
    const p = data(file);
    for (const s of p.surfaces) assert.ok(s.glass === "air" || glasses[s.glass], `${file}: glass ${s.glass}`);
    assert.deepEqual(p.surfaces.map((/** @type {any} */ s) => s.semiDiameter), semiDiameters(p, glasses));
  });
}

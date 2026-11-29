// Wavelengths in the camera trial's tracer (leaf twJXv2, part 4): the task's one formula for the index at a
// wavelength, a two-term Cauchy fit through the d, F and C lines from the wire's nd and Abbe number, and a lens moved
// to a wavelength. The checker and every leg read the same formula, so its terms are pinned here as numbers.
import { test } from "node:test";
import assert from "node:assert/strict";
import { traceRay, indexAt, atWavelength, LINES } from "../checker/trace.js";

test("the index at a wavelength: nd at the d line, nF − nC = (nd − 1) / vd, higher toward the blue, and no dispersion for an Abbe number of 0", () => {
  assert.deepEqual(LINES, { d: 587.6, F: 486.1, C: 656.3 });
  const nd = 1.64238, vd = 48;
  assert.ok(Math.abs(indexAt(nd, vd, 587.6) - nd) < 1e-12);
  assert.ok(Math.abs(indexAt(nd, vd, 486.1) - indexAt(nd, vd, 656.3) - (nd - 1) / vd) < 1e-12);
  assert.ok(indexAt(nd, vd, 450) > indexAt(nd, vd, 486.1) && indexAt(nd, vd, 486.1) > nd && nd > indexAt(nd, vd, 656.3));
  // the terms themselves, so a second reading of the formula has a number to meet
  const B = (nd - 1) / (vd * (1 / 486.1 ** 2 - 1 / 656.3 ** 2)), A = nd - B / 587.6 ** 2;
  assert.ok(Math.abs(indexAt(nd, vd, 500) - (A + B / 500 ** 2)) < 1e-12);
  // by hand: 0.64238 / 48 = 0.0133829, over 4.23203e-6 − 2.32165e-6 = 1.91038e-6
  assert.ok(Math.abs(B - 7005.34) < 0.01, String(B));
  assert.ok(Math.abs(A - 1.62209) < 1e-5, String(A));
  assert.equal(indexAt(1, 0, 450), 1, "air: index 1 and an Abbe number of 0");
  assert.equal(indexAt(1.5, 0, 450), 1.5);
});

test("a lens at a wavelength is the wire's lens with each index moved to it, and nothing else changed", () => {
  const lens = [{ radius: 100, thickness: 2, index: 1.5, abbe: 50, semi: 5, stop: true }, { radius: -100, thickness: 0, index: 1, abbe: 0, semi: 6, stop: false }];
  const blue = atWavelength(lens, 486.1);
  assert.deepEqual(blue.map((s) => ({ ...s, index: 0 })), lens.map((s) => ({ ...s, index: 0 })));
  assert.ok(Math.abs(blue[0].index - indexAt(1.5, 50, 486.1)) < 1e-12 && blue[1].index === 1);
  assert.deepEqual(atWavelength(lens, 587.6).map((s) => Number(s.index.toFixed(12))), [1.5, 1]);
  // a singlet focuses blue short of red: the back focus of a paraxial ray moves by about f / vd between F and C
  const focus = (/** @type {number} */ nm) => { const out = traceRay(atWavelength(lens, nm), [0, 0.05, -50], [0, 0, 1]); assert.ok(out); return out.p[2] - (out.p[1] / out.d[1]) * out.d[2]; };
  const shift = focus(656.3) - focus(486.1);
  assert.ok(Math.abs(shift - 100.334 / 50) < 0.05, String(shift));
});

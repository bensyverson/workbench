// The camera trial checker's own tracer against closed forms: a thick singlet's back focus, where a point's image
// lands, how wide a defocused point's blur is, a disc's image, a flat surface's refraction, and the film statistics.
import { test } from "node:test";
import assert from "node:assert/strict";
import { traceRay, expose, filmStats, sourcePoints } from "../checker/trace.js";

/** A biconvex singlet, R = ±100 mm, 2 mm thick, n = 1.5, with the stop at its first surface. @param {number} semi */
const singlet = (semi) => [
  { radius: 100, thickness: 2, index: 1.5, semi, stop: true },
  { radius: -100, thickness: 0, index: 1, semi: semi + 1, stop: false },
];
// the lensmaker's equation for a thick lens: 1/f = (n-1)(1/R1 - 1/R2 + (n-1)t/(n R1 R2))
const F = 1 / (0.5 * (1 / 100 + 1 / 100 - (0.5 * 2) / (1.5 * 100 * 100)));
const BFL = F * (1 - (0.5 * 2) / (1.5 * 100));
// the image distance behind the last vertex for an object `s` in front of the first: Gauss's equation between the
// principal planes, which sit F - BFL inside each vertex (the lens is symmetric)
const H = F - BFL;
const imageBehind = (/** @type {number} */ s) => 1 / (1 / F - 1 / (s + H)) - H;
const fine = { width: 20, height: 20, cols: 400, rows: 400 };

test("a ray parallel to the axis crosses it at the thick-lens back focal length", () => {
  const out = traceRay(singlet(5), [0, 0.5, -50], [0, 0, 1]);
  assert.ok(out);
  const t = -out.p[1] / out.d[1];
  assert.ok(Math.abs(t * out.d[2] + out.p[2] - 2 - BFL) < 0.01, `${t * out.d[2] + out.p[2] - 2} vs ${BFL}`);
  assert.ok(Math.abs(F - 100.334) < 0.001 && Math.abs(BFL - 99.666) < 0.001);
});

test("a ray outside a surface's semi-diameter is blocked, and one that misses the sphere is too", () => {
  assert.equal(traceRay(singlet(5), [0, 5.5, -50], [0, 0, 1]), null);
  assert.equal(traceRay(singlet(200), [0, 150, -50], [0, 0, 1]), null);
  assert.ok(traceRay(singlet(5), [0, 4.9, -50], [0, 0, 1]));
});

test("a flat surface refracts by Snell's law", () => {
  const flat = [{ radius: 0, thickness: 0, index: 1.5, semi: 50, stop: true }];
  const a = Math.PI / 6;
  const out = traceRay(flat, [0, -10 * Math.tan(a), -10], [0, Math.sin(a), Math.cos(a)]);
  assert.ok(out);
  assert.ok(Math.abs(out.p[1]) < 1e-9 && Math.abs(out.p[2]) < 1e-9);
  assert.ok(Math.abs(Math.asin(out.d[1]) - Math.asin(Math.sin(a) / 1.5)) < 1e-12);
});

test("film statistics: one cell, two cells, and an empty film", () => {
  const film = { width: 4, height: 2, cols: 4, rows: 2 };
  const one = new Array(8).fill(0); one[4 + 3] = 7;   // the top right cell
  assert.deepEqual(filmStats(one, film), { total: 7, x: 1.5, y: 0.5, rms: 0 });
  const two = new Array(8).fill(0); two[0] = 1; two[1] = 3;   // the bottom row's first two cells
  const s = filmStats(two, film);
  assert.ok(Math.abs(s.x - -0.75) < 1e-12 && Math.abs(s.y - -0.5) < 1e-12 && Math.abs(s.rms - Math.sqrt(0.1875)) < 1e-12, JSON.stringify(s));
  assert.deepEqual(filmStats(new Array(8).fill(0), film), { total: 0, x: 0, y: 0, rms: 0 });
});

test("a point's image lands inverted, at the magnification Gauss's equation gives", () => {
  const s = 1000, behind = imageBehind(s);
  const film = expose(singlet(3), { ...fine, behind }, sourcePoints({ kind: "light", x: 50, y: -30, distance: s }));
  const st = filmStats(film, fine);
  const m = (behind + H) / (s + H);
  assert.ok(st.total > 0);
  assert.ok(Math.abs(st.x - -50 * m) < 0.05 && Math.abs(st.y - 30 * m) < 0.05, `${st.x}, ${st.y} vs ${-50 * m}, ${30 * m}`);
  assert.ok(st.rms < 0.08, `in focus, the blur is small: ${st.rms}`);
});

test("a defocused point's blur is the geometric one: the opening's cone cut by the film", () => {
  // a small opening: at semi 6 the singlet's spherical aberration alone widens the blur 5% past the closed form
  const s = 1000, focus = imageBehind(s), semi = 3, off = 8;
  const film = expose(singlet(semi), { ...fine, behind: focus + off }, sourcePoints({ kind: "light", x: 0, y: 0, distance: s }));
  const st = filmStats(film, fine);
  // a disc of radius semi × off / focus, evenly lit: its RMS radius is its radius over √2
  const expected = (semi * off / focus) / Math.SQRT2;
  assert.ok(Math.abs(st.x) < 0.01 && Math.abs(st.y) < 0.01);
  assert.ok(Math.abs(st.rms - expected) < 0.05 * expected, `${st.rms} vs ${expected}`);
});

test("a disc's image is a disc of its size times the magnification", () => {
  const s = 1000, behind = imageBehind(s), r = 40;
  const points = sourcePoints({ kind: "disc", x: 20, y: 0, distance: s, radius: r });
  assert.ok(points.length > 50);
  assert.ok(Math.abs(points.reduce((a, p) => a + p.share, 0) - 1) < 1e-12);
  const st = filmStats(expose(singlet(3), { ...fine, behind }, points), fine);
  const m = (behind + H) / (s + H);
  assert.ok(Math.abs(st.x - -20 * m) < 0.05 && Math.abs(st.y) < 0.05, `${st.x}, ${st.y}`);
  assert.ok(Math.abs(st.rms - r * m / Math.SQRT2) < 0.05 * r * m, `${st.rms} vs ${r * m / Math.SQRT2}`);
});

test("light that misses the film is not counted, and a closed stop passes none", () => {
  const far = expose(singlet(3), { ...fine, behind: imageBehind(1000) }, sourcePoints({ kind: "light", x: 5000, y: 0, distance: 1000 }));
  assert.equal(filmStats(far, fine).total, 0);
  const shut = singlet(3);
  shut[0] = { ...shut[0], semi: 0 };
  assert.equal(filmStats(expose(shut, { ...fine, behind: 100 }, sourcePoints({ kind: "light", x: 0, y: 0, distance: 1000 })), fine).total, 0);
});

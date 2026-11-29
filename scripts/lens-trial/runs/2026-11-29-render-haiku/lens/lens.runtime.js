import { defineRuntime } from "kit/define";
import { lens } from "./lens.grammar.js";

// The trace. Pure: the same record, params and glass table always give the same state.
// It runs as a demand part, so it steps at 0 and again whenever a param changes.

const RAY_FRACTIONS = [-1, -0.5, 0, 0.5, 1];   // entrance heights, as fractions of the axial marginal height
const ARC_STEPS = 16;                           // segments per surface outline
const START_Z = -20;                            // rays start this far in front of the first vertex

function glassIndex(glasses, code) {
  if (code === "air") return 1;
  const g = glasses[code];
  return g === undefined ? null : g.nd;
}

// Paraxial trace of the axis (y = 1 at the first surface, angle 0): EFL and BFL, in mm.
// Refraction: n'u' = nu - y c (n' - n); transfer: y += t * (nu / n).
function paraxial(surfaces) {
  let nu = 0;
  let y = 1;
  let n = 1;
  let yLast = 1;
  for (let i = 0; i < surfaces.length; i++) {
    const s = surfaces[i];
    const c = s.R === 0 ? 0 : 1 / s.R;
    nu = nu - y * c * (s.nAfter - n);
    yLast = y;
    n = s.nAfter;
    if (i < surfaces.length - 1) y = y + (s.t * nu) / n;
  }
  return { efl: -n / nu, bfl: (-yLast * n) / nu };
}

// Real trace of one ray through every sphere, with Snell's law in vector form.
// Returns the ray's segments as { a, b, kind } and nothing else.
function traceRay(surfaces, h, theta, zImg, half) {
  const segments = [];
  const d = [Math.cos(theta), Math.sin(theta)];
  let P = [START_Z, h + START_Z * Math.tan(theta)];
  let nPrev = 1;
  let alive = true;
  for (const s of surfaces) {
    let H;
    let N;
    if (s.R === 0) {
      const t = (s.z - P[0]) / d[0];
      H = [P[0] + t * d[0], P[1] + t * d[1]];
      N = [1, 0];
    } else {
      const C = [s.z + s.R, 0];
      const w = [P[0] - C[0], P[1] - C[1]];
      const b = w[0] * d[0] + w[1] * d[1];
      const cc = w[0] * w[0] + w[1] * w[1] - s.R * s.R;
      const disc = b * b - cc;
      if (disc < 0) {
        alive = false;
        break;
      }
      const sq = Math.sqrt(disc);
      const t1 = -b - sq;
      const t2 = -b + sq;
      const z1 = P[0] + t1 * d[0];
      const z2 = P[0] + t2 * d[0];
      const t = Math.abs(z1 - s.z) <= Math.abs(z2 - s.z) ? t1 : t2;
      H = [P[0] + t * d[0], P[1] + t * d[1]];
      N = [(H[0] - C[0]) / Math.abs(s.R), (H[1] - C[1]) / Math.abs(s.R)];
    }
    segments.push({ a: P, b: H, kind: "ray" });
    if (Math.abs(H[1]) > s.semi) {
      segments[segments.length - 1].kind = "miss";
      alive = false;
      break;
    }
    if (N[0] * d[0] + N[1] * d[1] > 0) N = [-N[0], -N[1]];
    const eta = nPrev / s.nAfter;
    const c = -(N[0] * d[0] + N[1] * d[1]);
    const k = 1 - eta * eta * (1 - c * c);
    if (k < 0) {
      segments[segments.length - 1].kind = "miss";
      alive = false;
      break;
    }
    const sq = Math.sqrt(k);
    const nd = [eta * d[0] + (eta * c - sq) * N[0], eta * d[1] + (eta * c - sq) * N[1]];
    const len = Math.hypot(nd[0], nd[1]);
    d[0] = nd[0] / len;
    d[1] = nd[1] / len;
    P = H;
    nPrev = s.nAfter;
  }
  if (alive) {
    const t = (zImg - P[0]) / d[0];
    const E = [P[0] + t * d[0], P[1] + t * d[1]];
    const hit = t > 0 && d[0] > 0 && Math.abs(E[1]) <= half;
    segments.push({ a: P, b: E, kind: hit ? "ray" : "miss" });
  }
  return segments;
}

// The outline of one surface, y from -h to h, as points [z, y].
function outlinePoints(s, h) {
  const pts = [];
  for (let j = 0; j <= ARC_STEPS; j++) {
    const y = -h + (2 * h * j) / ARC_STEPS;
    let z = s.z;
    if (s.R !== 0) {
      const sq = Math.sqrt(Math.max(0, s.R * s.R - y * y));
      z = s.z + s.R - Math.sign(s.R) * sq;
    }
    pts.push([z, y]);
  }
  return pts;
}

function solve(record, ctx) {
  const glasses = ctx.files.glasses.glasses;
  const field = ctx.params.field;
  const fNumber = ctx.params.fNumber;
  const half = record.film.half;

  const surfaces = [];
  let error = "";
  let z = 0;
  for (const s of record.surface ?? []) {
    const nAfter = glassIndex(glasses, s.glass);
    if (nAfter === null) error = error === "" ? `glass ${s.glass} is not in glasses.json` : error;
    surfaces.push({
      R: s.radius,
      t: s.thickness ?? 0,
      glass: s.glass,
      nAfter: nAfter === null ? 1 : nAfter,
      semi: s.semi,
      stop: s.stop === true,
      z,
    });
    z += s.thickness ?? 0;
  }
  if (surfaces.length === 0) error = error === "" ? "the lens has no surfaces" : error;

  const base = { lines: [], handles: [], fieldDeg: field, fNumber, caption: "", error: "" };
  if (error !== "") return { ...base, efl: 0, bfl: 0, error };

  const { efl, bfl } = paraxial(surfaces);
  if (!Number.isFinite(efl) || !Number.isFinite(bfl)) {
    return { ...base, efl: 0, bfl: 0, error: "the lens has no power" };
  }

  const zLast = surfaces[surfaces.length - 1].z;
  const zImg = zLast + bfl;
  const lines = [];

  // Axis, image plane, lens outlines and glass rims, stop blades.
  lines.push({ a: [START_Z - 10, 0], b: [zImg + 10, 0], kind: "axis" });
  lines.push({ a: [zImg, -half], b: [zImg, half], kind: "image" });
  for (let i = 0; i < surfaces.length; i++) {
    const s = surfaces[i];
    const pts = outlinePoints(s, Math.min(s.semi, Math.abs(s.R || Infinity)));
    for (let j = 0; j < pts.length - 1; j++) lines.push({ a: pts[j], b: pts[j + 1], kind: "lens" });
    if (s.stop) {
      lines.push({ a: [s.z, s.semi + 2], b: [s.z, s.semi + 14], kind: "stop" });
      lines.push({ a: [s.z, -s.semi - 2], b: [s.z, -s.semi - 14], kind: "stop" });
    }
    const next = surfaces[i + 1];
    if (next !== undefined && s.glass !== "air") {
      const h = Math.min(s.semi, next.semi);
      const top0 = outlinePoints(s, h);
      const top1 = outlinePoints(next, h);
      lines.push({ a: top0[ARC_STEPS], b: top1[ARC_STEPS], kind: "lens" });
      lines.push({ a: top0[0], b: top1[0], kind: "lens" });
    }
  }

  // Rays: an axial fan and a fan at the field angle, each from the axial marginal height.
  const a = efl / (2 * fNumber);
  const theta = (field * Math.PI) / 180;
  for (const angle of [0, theta]) {
    for (const f of RAY_FRACTIONS) {
      for (const seg of traceRay(surfaces, a * f, angle, zImg, half)) lines.push(seg);
    }
  }

  // Handles: one per surface, at its centre of curvature, dragged along the axis to set its radius.
  const handles = surfaces.map((s, i) => ({
    at: [s.z + s.R, 0],
    target: `arg.${ctx.part}.surface#${i}:0.radius`,
  }));

  const caption =
    `EFL ${efl.toFixed(2)} mm   BFL ${bfl.toFixed(2)} mm   f/${fNumber.toFixed(2)}   ` +
    `field ${field.toFixed(1)}°   image ${(2 * half).toFixed(1)} mm`;

  return { efl, bfl, fieldDeg: field, fNumber, caption, error: "", lines, handles };
}

export const lensRuntime = defineRuntime(lens, {
  clock: (record) => ({ demand: true }),
  init: (record, ctx) => solve(record, ctx),
  step(state, ctx) {
    return solve(ctx.record, ctx);
  },
  events: { in: {}, out: {} },
});

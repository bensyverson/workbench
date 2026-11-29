import { defineRuntime } from "kit/define";
import { lensbench } from "./lensbench.grammar.js";

// Where the trace lives: here, in plain JavaScript. A runtime is not lowered, so it may loop and
// hold the iterations a ray trace needs; the glass table is read from ctx.files.glasses, which only a
// runtime is handed. Everything below is a pure function of the record and the table, so each step
// computes the same state again.

const LEAD = 30; // mm in front of the first vertex where every ray starts
const FAN = [-1, -0.5, 0, 0.5, 1]; // entrance heights, as fractions of the paraxial marginal height
const SAMPLES = 12; // outline samples on each side of the axis, per surface
const MIN_RADIUS = 0.5;

function emptyState() {
  return { efl: 0, bfl: 0, problem: "", imageX: 0, imageHalf: 0, curves: [], outline: [], segs: [] };
}

const fin = (v) => (Number.isFinite(v) ? v : 0);

function surfacesOf(record, files) {
  const out = [];
  const items = record.surface;
  let z = 0;
  for (let i = 0; i < items.length; i++) {
    const it = items[i];
    const last = i === items.length - 1;
    let n = 1;
    if (it.glass !== "air") {
      const table = files && files.glasses && files.glasses.glasses;
      if (!table || !Object.prototype.hasOwnProperty.call(table, it.glass)) {
        return { problem: `glass "${it.glass}" at ${it.face} is not in glasses.json` };
      }
      n = table[it.glass].nd;
    }
    const flat = it.radius == null;
    if (!flat && Math.abs(it.radius) < MIN_RADIUS) {
      return { problem: `radius of ${it.face} is too small to trace (${it.radius})` };
    }
    out.push({
      name: it.face,
      flat,
      R: flat ? 0 : it.radius,
      z,
      semi: it.semi,
      n,
      t: last ? null : it.thickness,
      solid: it.glass === "air" ? 0 : 1,
      stop: it.face === record.stop,
    });
    if (!last) z += it.thickness;
  }
  return { surfs: out };
}

// Paraxial trace of a ray at height 1 entering parallel to the axis: returns the EFL and the BFL.
// Refraction: n'u' = nu - y(n' - n)c, with c = 1/R; transfer: y += t u'.
function paraxial(surfs) {
  let y = 1;
  let nu = 0;
  let nPrev = 1;
  for (const s of surfs) {
    const c = s.flat ? 0 : 1 / s.R;
    nu -= y * (s.n - nPrev) * c;
    nPrev = s.n;
    if (s.t != null) y += s.t * (nu / s.n);
  }
  const uLast = nu / nPrev;
  return { efl: -1 / uLast, bfl: -y / uLast };
}

// An exact trace of one ray through every surface, in the meridian plane. The ray starts at x0 with
// height y0 and angle th. Each surface is hit at the root nearest its vertex, and refracted by
// Snell's law in vector form. With clip, a ray outside a surface's semi-diameter stops there (lost 1);
// a total internal reflection stops it (lost 2); a ray that misses a sphere stops (lost 3).
function traceRay(surfs, x0, y0, th, xImg, clip) {
  let px = x0;
  let py = y0;
  let ux = Math.cos(th);
  let uy = Math.sin(th);
  let nPrev = 1;
  let lost = 0;
  const pts = [{ x: px, y: py }];
  const hits = [];
  for (const s of surfs) {
    let hx;
    let hy;
    let nx;
    let ny;
    if (s.flat) {
      if (Math.abs(ux) < 1e-12) {
        lost = 3;
        break;
      }
      hx = s.z;
      hy = py + ((s.z - px) / ux) * uy;
      nx = 1;
      ny = 0;
    } else {
      const R = Math.abs(s.R);
      const cx = s.z + s.R;
      const ox = px - cx;
      const b = ox * ux + py * uy;
      const c = ox * ox + py * py - R * R;
      const disc = b * b - c;
      if (disc < 0) {
        lost = 3;
        break;
      }
      const sq = Math.sqrt(disc);
      const t1 = -b - sq;
      const t2 = -b + sq;
      const t = Math.abs(px + t1 * ux - s.z) <= Math.abs(px + t2 * ux - s.z) ? t1 : t2;
      hx = px + t * ux;
      hy = py + t * uy;
      nx = (hx - cx) / R;
      ny = hy / R;
    }
    hits.push(hy);
    pts.push({ x: hx, y: hy });
    if (clip && Math.abs(hy) > s.semi) {
      lost = 1;
      break;
    }
    if (nx * ux + ny * uy > 0) {
      nx = -nx;
      ny = -ny;
    }
    const cosI = -(nx * ux + ny * uy);
    const eta = nPrev / s.n;
    const k = 1 - eta * eta * (1 - cosI * cosI);
    if (k < 0) {
      lost = 2;
      break;
    }
    const f = eta * cosI - Math.sqrt(k);
    ux = eta * ux + f * nx;
    uy = eta * uy + f * ny;
    const m = Math.hypot(ux, uy);
    ux /= m;
    uy /= m;
    nPrev = s.n;
    px = hx;
    py = hy;
  }
  if (lost === 0 && xImg != null && Math.abs(ux) > 1e-12) {
    pts.push({ x: xImg, y: py + ((xImg - px) / ux) * uy });
  }
  return { pts, hits, lost };
}

// The entrance height that sends a ray at angle th through the centre of the aperture stop: a secant
// search on the height where the ray crosses the stop.
function chiefHeight(surfs, stopIdx, th) {
  const at = (y) => {
    const h = traceRay(surfs, -LEAD, y, th, null, false).hits[stopIdx];
    return h == null ? NaN : h;
  };
  let a = 0;
  let b = 1;
  let fa = at(a);
  let fb = at(b);
  for (let k = 0; k < 40 && Math.abs(fb) > 1e-9; k++) {
    if (!Number.isFinite(fa) || !Number.isFinite(fb) || fb === fa) break;
    const c = b - (fb * (b - a)) / (fb - fa);
    a = b;
    fa = fb;
    b = c;
    fb = at(b);
  }
  return Number.isFinite(b) ? b : 0;
}

function buildState(record, files) {
  const sr = surfacesOf(record, files);
  if (sr.problem) return { ...emptyState(), problem: sr.problem };
  const surfs = sr.surfs;
  const pax = paraxial(surfs);
  if (!Number.isFinite(pax.efl) || !Number.isFinite(pax.bfl)) {
    return { ...emptyState(), problem: "the lens has no paraxial focus" };
  }
  const last = surfs[surfs.length - 1];
  const xImg = last.z + pax.bfl;
  const stopIdx = surfs.findIndex((s) => s.stop);
  const h0 = pax.efl / (2 * record.aperture); // the entrance pupil's radius, from the f-number

  const angle = (record.fieldAngle * Math.PI) / 180;
  const fields = record.fieldAngle === 0 ? [0] : [0, angle, -angle];
  const rays = [];
  for (const th of fields) {
    const yc = th !== 0 && stopIdx >= 0 ? chiefHeight(surfs, stopIdx, th) : 0;
    for (const f of FAN) rays.push(traceRay(surfs, -LEAD, yc + f * h0, th, xImg, true));
  }

  const segs = [];
  for (const r of rays) {
    for (let k = 0; k + 1 < r.pts.length; k++) {
      segs.push({
        x0: fin(r.pts[k].x),
        y0: fin(r.pts[k].y),
        x1: fin(r.pts[k + 1].x),
        y1: fin(r.pts[k + 1].y),
        lost: r.lost ? 1 : 0,
      });
    }
  }

  const outline = [];
  surfs.forEach((s, i) => {
    for (let k = 0; k <= SAMPLES * 2; k++) {
      const y = -s.semi + (s.semi * 2 * k) / (SAMPLES * 2);
      const x = s.flat ? s.z : s.z + s.R - Math.sign(s.R) * Math.sqrt(Math.max(0, s.R * s.R - y * y));
      outline.push({ s: i, x: fin(x), y: fin(y), solid: s.solid });
    }
  });

  // One Grip per curved surface: its radius is dragged at the rim, and the centre of curvature is the
  // scale's centre, so the new radius is the distance the pointer has from that centre.
  const curves = [];
  for (const s of surfs) {
    if (s.flat) continue;
    const rx = s.z + s.R - Math.sign(s.R) * Math.sqrt(Math.max(0, s.R * s.R - s.semi * s.semi));
    curves.push({
      name: s.name,
      target: "arg." + s.name + ".radius:0",
      cx: fin(s.z + s.R),
      cy: 0,
      rx: fin(rx),
      ry: fin(s.semi),
    });
  }

  return {
    efl: pax.efl,
    bfl: pax.bfl,
    problem: "",
    imageX: fin(xImg),
    imageHalf: record.film.height / 2,
    curves,
    outline,
    segs,
  };
}

export const lensbenchRuntime = defineRuntime(lensbench, {
  clock: () => ({ tick: 0.1 }),
  init: () => emptyState(),
  step(state, ctx) {
    return buildState(ctx.record, ctx.files);
  },
  events: { in: {}, out: {} },
});

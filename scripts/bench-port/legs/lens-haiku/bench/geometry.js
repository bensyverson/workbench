// Geometry: glass indices, sag, the geometry checks and the built system. Bench port of original/optics/geometry.js.

const SPLIT = 0.69;
const FALLBACK_ND = 1.5168;
const FALLBACK_VD = 64.17;

export function indices(nd, vd) {
  const delta = (nd - 1) / vd;
  return [nd + SPLIT * delta, nd, nd - (1 - SPLIT) * delta];
}

export function sag(r, y) {
  if (r === 0) return 0;
  return r - Math.sign(r) * Math.sqrt(Math.max(0, r * r - y * y));
}

export function geometryProblems(surface) {
  const out = [];
  for (let i = 0; i < surface.length; i++) {
    const s = surface[i];
    if (s.radius !== 0 && Math.abs(s.radius) < s.size) {
      out.push({ index: i, kind: "radius", gap: false, y: 0 });
    }
    if (i < surface.length - 1) {
      const next = surface[i + 1];
      if (next != null) {
        const y = Math.min(s.size, next.size);
        const edge = (s.t ?? 0) + sag(next.radius, y) - sag(s.radius, y);
        if (edge < 0.05) {
          out.push({ index: i, kind: "edge", gap: s.glass === "air", y: y });
        }
      }
    }
  }
  return out;
}

export function buildSystem(surface, catalog) {
  const surf = [];
  const unknown = [];
  let z = 0;
  let stopI = -1;
  for (let i = 0; i < surface.length; i++) {
    const s = surface[i];
    const isStop = (s.stop ?? false) === true;
    if (isStop && stopI < 0) stopI = i;
    let nd = 1;
    let vd = 0;
    // Air is [1, 1, 1]. A literal here made the pushed record's field a growable list that indices() cannot meet, so
    // indices(1, 1) gives the same three values (delta is 0) with the fixed type.
    let n = indices(1, 1);
    if (s.glass !== "air") {
      let found = false;
      for (const g of catalog) {
        if (g.code === s.glass) {
          found = true;
          nd = g.nd;
          vd = g.vd;
        }
      }
      if (!found) {
        unknown.push(i);
        nd = FALLBACK_ND;
        vd = FALLBACK_VD;
      }
      n = indices(nd, vd);
    }
    const t = s.t ?? 0;
    surf.push({ z: z, r: s.radius, c: s.radius === 0 ? 0 : 1 / s.radius, semi: s.size, n: n, nd: nd, vd: vd, stop: isStop, glass: s.glass, t: t });
    z += t;
  }
  return { surf: surf, stopI: stopI, rs: 0, unknown: unknown };
}

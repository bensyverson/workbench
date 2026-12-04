const SPLIT = 0.69;
const FALLBACK = { nd: 1.5168, vd: 64.17 };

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
  const n = surface.length;
  let i = -1;
  for (const s of surface) {
    i++;
    if (s.radius !== 0 && Math.abs(s.radius) < s.size) {
      out.push({ index: i, kind: "radius", gap: false, y: 0 });
    }
    if (i < n - 1) {
      const next = surface[i + 1];
      if (next == null) continue;
      const y = Math.min(s.size, next.size);
      const { t } = s;
      const edge = (t ?? 0) + sag(next.radius, y) - sag(s.radius, y);
      if (edge < 0.05) {
        out.push({ index: i, kind: "edge", gap: s.glass === "air", y });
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
  let i = -1;
  for (const s of surface) {
    i++;
    let nd = 1;
    let vd = 0;
    if (s.glass !== "air") {
      let found = false;
      for (const g of catalog) {
        if (g.code === s.glass) {
          found = true;
          nd = g.nd;
          vd = g.vd;
          break;
        }
      }
      if (!found) {
        unknown.push(i);
        nd = FALLBACK.nd;
        vd = FALLBACK.vd;
      }
    }
    const n = s.glass === "air" ? [1, 1, 1] : indices(nd, vd);
    const { stop: isStop, t: written } = s;
    const stop = isStop ?? false;
    if (stop && stopI < 0) stopI = i;
    const t = written ?? 0;
    surf.push({ z, r: s.radius, c: s.radius === 0 ? 0 : 1 / s.radius, semi: s.size, n, nd, vd, stop, glass: s.glass, t });
    z += t;
  }
  return { surf, stopI, rs: 0, unknown };
}

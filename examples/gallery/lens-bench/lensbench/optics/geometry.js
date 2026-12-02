// The prescription as numbers: glass indices at three wavelengths, surface positions, and the geometry checks.

export const WAVES = ["F", "d", "C"];   // blue, green, red: 486.1, 587.6 and 656.3 nm
export const FALLBACK = { nd: 1.5168, vd: 64.17 };

// nF - nC = (nd - 1) / vd; d sits SPLIT of the way up from C to F (the normal-glass line).
const SPLIT = 0.69;

/** The glass index at F, d and C. */
export function indices(nd, vd) {
  const delta = (nd - 1) / vd;
  return [nd + SPLIT * delta, nd, nd - (1 - SPLIT) * delta];
}

/**
 * The catalog from glasses.csv's text: { <six-digit code>: { name, nd, vd } }. The values are typical catalog numbers rounded
 * to the precision the code carries, written from memory for exploration; the patent glasses are the values their patents print.
 * There is no partial-dispersion column, so no glass is anomalous and apochromatic correction cannot be modeled.
 */
export function parseCatalog(text) {
  const out = {};
  for (const line of text.split("\n").slice(1)) {
    const [code, name, nd, vd] = line.split(",");
    if (code !== undefined && code !== "") out[code] = { name, nd: Number(nd), vd: Number(vd) };
  }
  return out;
}

/** nd and vd as a six-digit code carries them; enough for the frame's size estimate, which has no catalog. */
export function codeIndex(code) {
  return { nd: 1 + Number(code.slice(0, 3)) / 1000, vd: Number(code.slice(3)) / 10 };
}

/** How far a sphere of radius r (0 is flat) lies behind its vertex at height y. */
export function sag(r, y) {
  if (r === 0) return 0;
  return r - Math.sign(r) * Math.sqrt(Math.max(0, r * r - y * y));
}

/** Problems a person can see in the numbers alone: [{ index, message }]. */
export function geometryProblems(surface) {
  const out = [];
  const n = surface.length;
  for (let i = 0; i < n; i++) {
    const s = surface[i];
    if (s.radius !== 0 && Math.abs(s.radius) < s.size) {
      out.push({ index: i, message: `surface ${i + 1}: radius ${s.radius} is smaller than its semi-diameter ${s.size}, so the sphere does not reach the edge` });
    }
    if (i < n - 1) {
      const next = surface[i + 1];
      const y = Math.min(s.size, next.size);
      const edge = (s.t ?? 0) + sag(next.radius, y) - sag(s.radius, y);
      if (edge < 0.05) {
        const what = s.glass === "air" ? "the air gap" : "the element";
        out.push({ index: i, message: `surfaces ${i + 1} and ${i + 2}: ${what} has an edge thickness of ${edge.toFixed(2)} mm at height ${y}, so the surfaces cross` });
      }
    }
  }
  return out;
}

/** The lens as the tracer reads it. `catalog` maps a code to { nd, vd }; a code it lacks becomes a stand-in crown and an error. */
export function buildSystem(surface, catalog) {
  const surf = [];
  const errors = [];
  let z = 0;
  surface.forEach((s, i) => {
    let nd = 1;
    let vd = 0;
    let n = [1, 1, 1];
    if (s.glass !== "air") {
      const g = catalog[s.glass];
      if (g === undefined) {
        errors.push(`surface ${i + 1}: glass ${s.glass} is not in the catalog (a stand-in crown is used)`);
        nd = FALLBACK.nd;
        vd = FALLBACK.vd;
      } else {
        nd = g.nd;
        vd = g.vd;
      }
      n = indices(nd, vd);
    }
    surf.push({ z, r: s.radius, c: s.radius === 0 ? 0 : 1 / s.radius, semi: s.size, n, nd, vd, stop: s.stop === true, glass: s.glass, t: s.t ?? 0 });
    z += s.t ?? 0;
  });
  return { surf, stopI: surf.findIndex((s) => s.stop), errors, rs: 0 };
}

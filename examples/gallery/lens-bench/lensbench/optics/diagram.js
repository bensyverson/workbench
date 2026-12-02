// The cross-section as numbers a view can draw as they stand: y is down on screen (the physical y negated).
import { aimedRay, atPlane } from "./trace.js";
import { FIELDS } from "./setup.js";
import { sag } from "./geometry.js";

const MAX_PTS = 24;

/**
 * The catalog glasses next to a surface's glass on the glass map: the nearest with a higher and a lower index, and with a
 * higher and a lower Abbe number ("" for none). A step through the catalog is a click.
 */
function neighbors(s, catalog) {
  const none = { ndUp: "", ndDown: "", vdUp: "", vdDown: "" };
  if (s.glass === "air") return none;
  const others = Object.entries(catalog).filter(([code]) => code !== s.glass).map(([code, g]) => ({ code, nd: g.nd, vd: g.vd }));
  const pick = (rows, key, other, up) => {
    const side = rows.filter((g) => (up ? g[key] > s[key] : g[key] < s[key]));
    side.sort((a, b) => Math.abs(a[key] - s[key]) + 0.01 * Math.abs(a[other] - s[other]) - (Math.abs(b[key] - s[key]) + 0.01 * Math.abs(b[other] - s[other])));
    return side.length > 0 ? side[0].code : "";
  };
  return { ndUp: pick(others, "nd", "vd", true), ndDown: pick(others, "nd", "vd", false), vdUp: pick(others, "vd", "nd", true), vdDown: pick(others, "vd", "nd", false) };
}

/** One entry per surface, with where each of its three handles sit and what each writes. */
export function surfaceList(sys, name, catalog) {
  return sys.surf.map((s, i) => {
    const yh = 0.6 * s.semi;
    // moving the radius by one unit moves the handle along the axis by k; the Grip's axis is that slope, kept off zero
    const k = s.r === 0 ? 0.01 : 1 - Math.abs(s.r) / Math.sqrt(Math.max(s.r * s.r - yh * yh, 1e-9));
    return {
      z: s.z, r: s.r, semi: s.semi, nd: s.nd, vd: s.vd, stop: s.stop, glass: s.glass,
      rs: s.stop ? sys.rs : s.semi,
      hx: s.z + sag(s.r, yh), hy: -yh, slope: Math.sign(k || 1) * Math.max(Math.abs(k), 0.002),
      sx: s.z + sag(s.r, s.semi), sy: -s.semi,
      ...neighbors(s, catalog),
      tr: `arg.${name}.surface#${i}:0.radius`, ts: `arg.${name}.surface#${i}:0.size`, tg: `arg.${name}.surface#${i}:0.glass`,
    };
  });
}

/** One entry per gap between surfaces: the handle sits on the next vertex, on the axis. */
export function gapList(sys, name) {
  const out = [];
  for (let i = 0; i < sys.surf.length - 1; i++) {
    out.push({ x: sys.surf[i + 1].z, t: sys.surf[i].t, tt: `arg.${name}.surface#${i}:0.t` });
  }
  return out;
}

/** Ray fans for the three field points, for each wavelength in `waves`, drawn through the image plane. */
export function rayList(S, waves, count) {
  const out = [];
  FIELDS.forEach((f, fi) => {
    for (const w of waves) {
      for (let k = 0; k < count; k++) {
        const p = count === 1 ? 0 : -1 + (2 * k) / (count - 1);
        const r = aimedRay(S.sys, w, S.cfg(f), 0, p);
        if (r === null) continue;
        const pts = r.pts.map((q) => [q[0], -q[1]]);
        if (r.ok && !r.blocked) {
          const at = atPlane(r, S.zImg);
          pts.push([S.zImg, -at[1]]);
        }
        out.push({ field: fi, wave: w, clipped: r.blocked || !r.ok, pts: pts.slice(0, MAX_PTS) });
      }
    }
  });
  return out;
}

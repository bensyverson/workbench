// Builds the ray jobs from Lens Bench's own modules and example lens, and runs the JS reference on them.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { buildSystem, parseCatalog } from "../../../examples/gallery/lens-bench/lensbench/optics/geometry.js";
import { setup, pupilGrid, FIELDS } from "../../../examples/gallery/lens-bench/lensbench/optics/setup.js";
import { aimedRay } from "../../../examples/gallery/lens-bench/lensbench/optics/trace.js";

const here = dirname(fileURLToPath(import.meta.url));
const lensDir = join(here, "../../../examples/gallery/lens-bench/lensbench");

/** The example's .surface({...}) literals, read from its source so nothing is retyped. */
function surfacesOf(name) {
  const src = readFileSync(join(lensDir, "examples", name + ".js"), "utf8");
  return [...src.matchAll(/\.surface\((\{[^}]*\})\)/g)].map((m) => new Function(`return (${m[1]})`)());
}

/**
 * A system and its field points as the workbench builds them (setup()), for a lens and an object distance (1e6 is infinity).
 * `fractions` are field fractions; the default is Lens Bench's FIELDS plus intermediate ones.
 */
export function scene(lensName = "double-gauss", objdist = 1e6, fractions = [0, 0.2, 0.4, 0.6, 0.7, 0.85, 1], fnumber = 2) {
  const catalog = parseCatalog(readFileSync(join(lensDir, "glasses.csv"), "utf8"));
  const sys = buildSystem(surfacesOf(lensName), catalog);
  const S = setup(sys, { sensor: 43.27, fnumber, objdist }, 0);
  return { sys, S, cfgs: fractions.map((f) => S.cfg(f)) };
}

/** The job: every field x wave x pupil point, as `aim_batch` reads it. Also returns the plain list for the JS reference. */
export function makeJob({ sys, cfgs }, K = 40) {
  const grid = pupilGrid(K);
  const rays = [];
  for (const cfg of cfgs) for (let w = 0; w < 3; w++) for (const [px, py] of grid) rays.push({ px, py, w, cfg });
  const words = new Float64Array(4 + sys.surf.length * 8 + rays.length * 6);
  words.set([sys.surf.length, sys.stopI, sys.rs, rays.length]);
  let o = 4;
  for (const s of sys.surf) {
    words.set([s.z, s.r, s.c, s.semi, s.n[0], s.n[1], s.n[2], s.stop ? 1 : 0], o);
    o += 8;
  }
  for (const r of rays) {
    words.set([r.px, r.py, r.w, r.cfg.dist, r.cfg.theta, r.cfg.height], o);
    o += 6;
  }
  return { words, rays, nsurf: sys.surf.length, headWords: 4 + sys.surf.length * 8 };
}

/** The JS reference over the rays: one result object (or null) per ray. */
export function runJs(sys, rays) {
  const out = new Array(rays.length);
  for (let k = 0; k < rays.length; k++) {
    const r = rays[k];
    out[k] = aimedRay(sys, r.w, r.cfg, r.px, r.py);
  }
  return out;
}

export { FIELDS };

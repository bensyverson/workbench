// First-order optics: focal length, back focus, pupil and magnification, per wavelength.

function run(surf, w, y1, u1) {
  let y = y1;
  let u = u1;
  let n = 1;
  let yStop = 0;
  let yLast = 0;
  for (let i = 0; i < surf.length; i++) {
    const s = surf[i];
    if (s.stop) yStop = y;
    yLast = y;
    u = (n * u - y * (s.n[w] - n) * s.c) / s.n[w];
    n = s.n[w];
    if (i < surf.length - 1) y += s.t * u;
  }
  return { u, yLast, yStop };
}

/**
 * The first-order facts for an object at objDist mm (0 is infinity).
 * `imgZ[w]` is where the paraxial image forms along the axis, from the first vertex, for F, d and C.
 */
export function firstOrder(sys, objDist) {
  const surf = sys.surf;
  const lastZ = surf[surf.length - 1].z;
  const inf = [0, 1, 2].map((w) => run(surf, w, 1, 0));
  const d = inf[1];
  if (Math.abs(d.u) < 1e-9) return { ok: false, efl: Infinity, imgZ: [0, 0, 0], infZ: [0, 0, 0], ys: 0, mag: 0, lastZ };
  const efl = -1 / d.u;
  const infZ = inf.map((r) => lastZ - r.yLast / r.u);
  const near = objDist === 0 ? inf : [0, 1, 2].map((w) => run(surf, w, 1, 1 / objDist));
  const imgZ = near.map((r) => (Math.abs(r.u) < 1e-9 ? 1e6 : lastZ - r.yLast / r.u));
  const mag = objDist === 0 ? 0 : (1 / objDist) / near[1].u;
  return { ok: efl > 0 && imgZ[1] < 1e5, efl, imgZ, infZ, ys: d.yStop, mag, lastZ };
}

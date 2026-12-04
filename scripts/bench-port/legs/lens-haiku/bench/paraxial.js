// First-order optics: focal length, back focus, pupil and magnification, per wavelength. Bench port of paraxial.js.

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
    const nw = s.n[w] ?? 1;
    u = (n * u - y * (nw - n) * s.c) / nw;
    n = nw;
    if (i < surf.length - 1) y += s.t * u;
  }
  return { u: u, yLast: yLast, yStop: yStop };
}

function imageAt(lastZ, r) {
  return lastZ - r.yLast / r.u;
}

export function firstOrder(sys, objDist) {
  const surf = sys.surf;
  let lastZ = 0;
  for (let i = 0; i < surf.length; i++) {
    lastZ = surf[i].z;
  }
  const inf0 = run(surf, 0, 1, 0);
  const inf1 = run(surf, 1, 1, 0);
  const inf2 = run(surf, 2, 1, 0);
  const d = inf1;
  if (Math.abs(d.u) < 1e-9) {
    return { ok: false, efl: Infinity, imgZ: [0, 0, 0], infZ: [0, 0, 0], ys: 0, mag: 0, lastZ: lastZ };
  }
  const efl = -1 / d.u;
  const infZ = [imageAt(lastZ, inf0), imageAt(lastZ, inf1), imageAt(lastZ, inf2)];
  let near0 = inf0;
  let near1 = inf1;
  let near2 = inf2;
  if (objDist !== 0) {
    near0 = run(surf, 0, 1, 1 / objDist);
    near1 = run(surf, 1, 1, 1 / objDist);
    near2 = run(surf, 2, 1, 1 / objDist);
  }
  const z0 = Math.abs(near0.u) < 1e-9 ? 1e6 : imageAt(lastZ, near0);
  const z1 = Math.abs(near1.u) < 1e-9 ? 1e6 : imageAt(lastZ, near1);
  const z2 = Math.abs(near2.u) < 1e-9 ? 1e6 : imageAt(lastZ, near2);
  const mag = objDist === 0 ? 0 : (1 / objDist) / near1.u;
  return { ok: efl > 0 && z1 < 1e5, efl: efl, imgZ: [z0, z1, z2], infZ: infZ, ys: d.yStop, mag: mag, lastZ: lastZ };
}

function paraxialRun(surf, w, y1, u1) {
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
  return { u, yLast, yStop };
}

function imageAt(r, lastZ) {
  return Math.abs(r.u) < 1e-9 ? 1000000 : lastZ - r.yLast / r.u;
}

export function firstOrder(sys, objDist) {
  const surf = sys.surf;
  const last = surf[surf.length - 1];
  const lastZ = last == null ? 0 : last.z;
  const inf0 = paraxialRun(surf, 0, 1, 0);
  const d = paraxialRun(surf, 1, 1, 0);
  const inf2 = paraxialRun(surf, 2, 1, 0);
  if (Math.abs(d.u) < 1e-9) return { ok: false, efl: Infinity, imgZ: [0, 0, 0], infZ: [0, 0, 0], ys: 0, mag: 0, lastZ };
  const efl = -1 / d.u;
  const infZ = [lastZ - inf0.yLast / inf0.u, lastZ - d.yLast / d.u, lastZ - inf2.yLast / inf2.u];
  const near0 = objDist === 0 ? inf0 : paraxialRun(surf, 0, 1, 1 / objDist);
  const near1 = objDist === 0 ? d : paraxialRun(surf, 1, 1, 1 / objDist);
  const near2 = objDist === 0 ? inf2 : paraxialRun(surf, 2, 1, 1 / objDist);
  const imgZ = [imageAt(near0, lastZ), imageAt(near1, lastZ), imageAt(near2, lastZ)];
  const mag = objDist === 0 ? 0 : (1 / objDist) / near1.u;
  return { ok: efl > 0 && imgZ[1] < 100000, efl, imgZ, infZ, ys: d.yStop, mag, lastZ };
}

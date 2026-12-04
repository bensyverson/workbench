// @ts-nocheck: Bench, read by the kit from this text
// The reference's first-order optics, in strict Bench. Never given to a leg.

// A loop to `surf.length` needs `surf[i]` read inside it; `.map` over [0, 1, 2] is written out.
const run = (surf, w, y1, u1) => {
  let y = y1;
  let u = u1;
  let n = 1;
  let yStop = 0;
  let yLast = 0;
  for (let i = 0; i < surf.length; i++) {
    const s = surf[i];
    if (s.stop) yStop = y;
    yLast = y;
    const next = s.n[w] ?? 0;
    u = (n * u - y * (next - n) * s.c) / next;
    n = next;
    if (i < surf.length - 1) y += s.t * u;
  }
  return { u, yLast, yStop };
};

const crossing = (lastZ, r) => lastZ - r.yLast / r.u;
const image = (lastZ, r) => (Math.abs(r.u) < 1e-9 ? 1e6 : lastZ - r.yLast / r.u);

export const firstOrder = (sys, objDist) => {
  const surf = sys.surf;
  const last = surf[surf.length - 1];
  const lastZ = last != null ? last.z : 0;
  const f = run(surf, 0, 1, 0);
  const d = run(surf, 1, 1, 0);
  const c = run(surf, 2, 1, 0);
  if (Math.abs(d.u) < 1e-9) return { ok: false, efl: Infinity, imgZ: [0, 0, 0], infZ: [0, 0, 0], ys: 0, mag: 0, lastZ };
  const efl = -1 / d.u;
  const infZ = [crossing(lastZ, f), crossing(lastZ, d), crossing(lastZ, c)];
  const u1 = objDist === 0 ? 0 : 1 / objDist;
  const nf = run(surf, 0, 1, u1);
  const nd = run(surf, 1, 1, u1);
  const nc = run(surf, 2, 1, u1);
  const imgZ = [image(lastZ, nf), image(lastZ, nd), image(lastZ, nc)];
  const mag = objDist === 0 ? 0 : (1 / objDist) / nd.u;
  return { ok: efl > 0 && imgZ[1] < 1e5, efl, imgZ, infZ, ys: d.yStop, mag, lastZ };
};

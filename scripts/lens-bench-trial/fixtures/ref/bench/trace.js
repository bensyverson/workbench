// The reference bench's optics: a paraxial trace (EFL, BFL) and real meridional rays through spherical surfaces.

/** @typedef {{ radius: number, thickness: number, glass: string }} Call */

/** The index after each surface, from the catalog. @param {Call[]} calls @param {Record<string, { nd: number }>} table */
export const indices = (calls, table) => calls.map((c) => (c.glass === "air" ? 1 : table[c.glass].nd));

/** Paraxial EFL and BFL for an object at infinity. @param {Call[]} calls @param {number[]} n */
export function paraxial(calls, n) {
  let nPrev = 1, nu = 0, y = 1, last = 1;
  calls.forEach((c, i) => {
    last = y;
    nu -= c.radius === 0 ? 0 : (y * (n[i] - nPrev)) / c.radius;
    nPrev = n[i];
    y += (c.thickness * nu) / nPrev;
  });
  return { efl: -1 / nu, bfl: -last / nu };
}

/**
 * One real ray entering the first surface's plane at height `h`, at angle `u` (radians) to the axis, drawn to the
 * image plane at `zImage`. Null when it is totally reflected or misses a surface.
 * @param {Call[]} calls @param {number[]} n @param {number} h @param {number} u @param {number} zImage
 * @returns {number[][] | null}
 */
export function realRay(calls, n, h, u, zImage) {
  let dz = Math.cos(u), dy = Math.sin(u);
  let pz = -20, py = h - 20 * Math.tan(u);
  const points = [[pz, py]];
  let zs = 0, n1 = 1;
  for (let i = 0; i < calls.length; i++) {
    const R = calls[i].radius;
    let t, nz, ny;
    if (R === 0) { t = (zs - pz) / dz; nz = -1; ny = 0; }
    else {
      const cz = zs + R, qz = pz - cz, b = dz * qz + dy * py, c0 = qz * qz + py * py - R * R, disc = b * b - c0;
      if (disc < 0) return null;
      t = -b - Math.sign(R) * Math.sqrt(disc);
      nz = (pz + t * dz - cz) / R; ny = (py + t * dy) / R;
    }
    pz += t * dz; py += t * dy;
    points.push([pz, py]);
    const mu = n1 / n[i], cosi = -(dz * nz + dy * ny), k = 1 - mu * mu * (1 - cosi * cosi);
    if (k < 0) return null;
    const g = mu * cosi - Math.sqrt(k);
    dz = mu * dz + g * nz; dy = mu * dy + g * ny;
    n1 = n[i];
    zs += calls[i].thickness;
  }
  const t = (zImage - pz) / dz;
  points.push([zImage, py + t * dy]);
  return points;
}

// @ts-nocheck: Bench, read by the kit from this text
// The reference's ray trace and aiming. Never given to a leg.

const ZL = -12;

// The trace itself returns one shape for every outcome (`at` -1 for no surface, zeros where nothing is known): a helper
// whose returns have different fields is typed as a union, and no field of a union can be read.
const ended = (ok, blocked, at, x, y, z, dx, dy, dz, pts) => ({ ok, blocked, at, x, y, z, dx, dy, dz, pts });
const lost = (blocked, at, pts) => ended(false, blocked, at, 0, 0, 0, 0, 0, 0, pts);

export const trace = (sys, w, ray, upTo, noClip) => {
  let x = ray.x;
  let y = ray.y;
  let z = ray.z;
  let dx = ray.dx;
  let dy = ray.dy;
  let dz = ray.dz;
  const pts = [[z, y]];
  const last = upTo < 0 ? sys.surf.length - 1 : upTo;
  let n = 1;
  for (let i = 0; i <= last; i++) {
    const s = sys.surf[i];
    if (s == null) break;
    const lz = z - s.z;
    let t = 0;
    if (s.c === 0) {
      if (dz < 1e-9) return lost(false, -1, pts);
      t = -lz / dz;
    } else {
      const b = x * dx + y * dy + lz * dz - s.r * dz;
      const c = x * x + y * y + lz * lz - 2 * s.r * lz;
      const disc = b * b - c;
      if (disc < 0) return lost(false, -1, pts);
      t = -b - Math.sign(s.r) * Math.sqrt(disc);
    }
    if (t < -1e-6) return lost(false, -1, pts);
    x += t * dx;
    y += t * dy;
    z += t * dz;
    pts.push([z, y]);
    const lim = s.stop ? sys.rs : s.semi;
    if (!noClip && x * x + y * y > lim * lim * 1.000001) return ended(true, true, i, 0, 0, 0, 0, 0, 0, pts);
    const n2 = s.n[w] ?? 0;
    if (n2 !== n) {
      let nx = 0;
      let ny = 0;
      let nz = -1;
      if (s.c !== 0) {
        nx = x / s.r;
        ny = y / s.r;
        nz = (z - s.z - s.r) / s.r;
      }
      const cosi = -(dx * nx + dy * ny + dz * nz);
      const eta = n / n2;
      const k = 1 - eta * eta * (1 - cosi * cosi);
      if (k < 0) return lost(true, i, pts);
      const f = eta * cosi - Math.sqrt(k);
      dx = eta * dx + f * nx;
      dy = eta * dy + f * ny;
      dz = eta * dz + f * nz;
      n = n2;
    }
  }
  return ended(true, false, -1, x, y, z, dx, dy, dz, pts);
};

// The result as the original shapes it: only the fields each outcome has.
const shaped = (r) => {
  if (r.at >= 0) return { ok: r.ok, blocked: r.blocked, at: r.at, pts: r.pts };
  if (!r.ok) return { ok: r.ok, blocked: r.blocked, pts: r.pts };
  return { ok: r.ok, blocked: r.blocked, x: r.x, y: r.y, z: r.z, dx: r.dx, dy: r.dy, dz: r.dz, pts: r.pts };
};

export const traceRay = (sys, w, ray, upTo, noClip) => shaped(trace(sys, w, ray, upTo, noClip));

export const atPlane = (ray, zPlane) => {
  const t = (zPlane - ray.z) / ray.dz;
  return [ray.x + t * ray.dx, ray.y + t * ray.dy];
};

// An exact (non-paraxial) ray trace through spherical surfaces, in three dimensions, and the aiming of rays through the stop.

const ZL = -12;   // where a ray's drawn path begins: this many mm before the first vertex

/**
 * Traces one ray through surfaces 0..upTo (all when upTo is -1). A ray outside a surface's semi-diameter (the stop's
 * opening for the stop) stops there with blocked: true, unless noClip. ok is false for a miss or total internal reflection.
 * pts are [z, y] at each surface hit.
 */
export function traceRay(sys, w, ray, upTo = -1, noClip = false) {
  let { x, y, z, dx, dy, dz } = ray;
  const pts = [[z, y]];
  const last = upTo < 0 ? sys.surf.length - 1 : upTo;
  let n = 1;
  for (let i = 0; i <= last; i++) {
    const s = sys.surf[i];
    const lz = z - s.z;
    let t;
    if (s.c === 0) {
      if (dz < 1e-9) return { ok: false, blocked: false, pts };
      t = -lz / dz;
    } else {
      const b = x * dx + y * dy + lz * dz - s.r * dz;
      const c = x * x + y * y + lz * lz - 2 * s.r * lz;
      const disc = b * b - c;
      if (disc < 0) return { ok: false, blocked: false, pts };
      t = -b - Math.sign(s.r) * Math.sqrt(disc);
    }
    if (t < -1e-6) return { ok: false, blocked: false, pts };
    x += t * dx;
    y += t * dy;
    z += t * dz;
    pts.push([z, y]);
    const lim = s.stop ? sys.rs : s.semi;
    if (!noClip && x * x + y * y > lim * lim * 1.000001) return { ok: true, blocked: true, at: i, pts };
    const n2 = s.n[w];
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
      if (k < 0) return { ok: false, blocked: true, at: i, pts };
      const f = eta * cosi - Math.sqrt(k);
      dx = eta * dx + f * nx;
      dy = eta * dy + f * ny;
      dz = eta * dz + f * nz;
      n = n2;
    }
  }
  return { ok: true, blocked: false, x, y, z, dx, dy, dz, pts };
}

/** Where a traced ray meets the plane z = zPlane: [x, y]. */
export function atPlane(r, zPlane) {
  const t = (zPlane - r.z) / r.dz;
  return [r.x + t * r.dx, r.y + t * r.dy];
}

/**
 * The ray through (qx, qy) on the first vertex plane, for a field point: an object at infinity at angle theta
 * (cfg.dist is 0) or at distance cfg.dist and height cfg.height.
 */
function launch(cfg, qx, qy) {
  let dx = 0;
  let dy;
  let dz;
  if (cfg.dist === 0) {
    dy = -Math.sin(cfg.theta);
    dz = Math.cos(cfg.theta);
  } else {
    const vy = qy - cfg.height;
    const len = Math.hypot(qx, vy, cfg.dist);
    dx = qx / len;
    dy = vy / len;
    dz = cfg.dist / len;
  }
  const t = -ZL / dz;
  return { x: qx - t * dx, y: qy - t * dy, z: ZL, dx, dy, dz };
}

/**
 * Finds the ray that crosses the stop plane at (px * rs, py * rs) for a field point and wavelength, and traces it in full.
 * Secant steps on the launch point, x and y apart. Null when no ray gets there.
 */
export function aimedRay(sys, w, cfg, px, py) {
  const tx = px * sys.rs;
  const ty = py * sys.rs;
  const zs = sys.surf[sys.stopI].z;
  let qx = tx;
  let qy = ty;
  if (cfg.dist === 0) {
    qy -= (-Math.sin(cfg.theta) / Math.cos(cfg.theta)) * zs;
  } else {
    const u = cfg.dist / (zs + cfg.dist);
    qx = tx * u;
    qy = cfg.height + (ty - cfg.height) * u;
  }
  let sx = 1;
  let sy = 1;
  let prev = null;
  for (let k = 0; k < 12; k++) {
    const r = traceRay(sys, w, launch(cfg, qx, qy), sys.stopI, true);
    if (!r.ok) return null;
    const ex = tx - r.x;
    const ey = ty - r.y;
    if (Math.abs(ex) < 1e-6 && Math.abs(ey) < 1e-6) return traceRay(sys, w, launch(cfg, qx, qy));
    if (prev !== null) {
      const gx = Math.abs(qx - prev.qx) > 1e-12 ? (r.x - prev.x) / (qx - prev.qx) : sx;
      const gy = Math.abs(qy - prev.qy) > 1e-12 ? (r.y - prev.y) / (qy - prev.qy) : sy;
      if (gx > 0.05 && gx < 20) sx = gx;
      if (gy > 0.05 && gy < 20) sy = gy;
    }
    prev = { qx, qy, x: r.x, y: r.y };
    qx += ex / sx;
    qy += ey / sy;
  }
  return null;
}

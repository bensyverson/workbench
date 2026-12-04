// An exact (non-paraxial) ray trace through spherical surfaces, and the aiming of rays through the stop. Bench port of trace.js.
// Every return here has one record shape: the original's optional keys are flags (hasAt, hasEnd) and zeros, see proposals.js.

const ZL = -12;

function rayOut(ok, blocked, pts, hasAt, at, hasEnd, x, y, z, dx, dy, dz) {
  return { ok: ok, blocked: blocked, pts: pts, hasAt: hasAt, at: at, hasEnd: hasEnd, x: x, y: y, z: z, dx: dx, dy: dy, dz: dz };
}

export function traceRay(sys, w, ray, upTo, noClip) {
  const surf = sys.surf;
  let x = ray.x;
  let y = ray.y;
  let z = ray.z;
  let dx = ray.dx;
  let dy = ray.dy;
  let dz = ray.dz;
  const pts = [[ray.z, ray.y]];
  const last = upTo < 0 ? surf.length - 1 : upTo;
  let n = 1;
  for (let i = 0; i < surf.length; i++) {
    if (i > last) break;
    const s = surf[i];
    const lz = z - s.z;
    let t = 0;
    if (s.c === 0) {
      if (dz < 1e-9) return rayOut(false, false, pts, false, 0, false, 0, 0, 0, 0, 0, 0);
      t = -lz / dz;
    } else {
      const b = x * dx + y * dy + lz * dz - s.r * dz;
      const c = x * x + y * y + lz * lz - 2 * s.r * lz;
      const disc = b * b - c;
      if (disc < 0) return rayOut(false, false, pts, false, 0, false, 0, 0, 0, 0, 0, 0);
      t = -b - Math.sign(s.r) * Math.sqrt(disc);
    }
    if (t < -1e-6) return rayOut(false, false, pts, false, 0, false, 0, 0, 0, 0, 0, 0);
    x += t * dx;
    y += t * dy;
    z += t * dz;
    pts.push([z, y]);
    const lim = s.stop ? sys.rs : s.semi;
    if (!noClip && x * x + y * y > lim * lim * 1.000001) return rayOut(true, true, pts, true, i, false, 0, 0, 0, 0, 0, 0);
    const n2 = s.n[w] ?? 1;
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
      if (k < 0) return rayOut(false, true, pts, true, i, false, 0, 0, 0, 0, 0, 0);
      const f = eta * cosi - Math.sqrt(k);
      dx = eta * dx + f * nx;
      dy = eta * dy + f * ny;
      dz = eta * dz + f * nz;
      n = n2;
    }
  }
  return rayOut(true, false, pts, false, 0, true, x, y, z, dx, dy, dz);
}

export function atPlane(ray, zPlane) {
  return planeHit(ray.x, ray.y, ray.z, ray.dx, ray.dy, ray.dz, zPlane);
}

// Where the ray at (x, y, z) with direction (dx, dy, dz) meets the plane z = zPlane: [x, y]. Shared by every trace record.
export function planeHit(x, y, z, dx, dy, dz, zPlane) {
  const t = (zPlane - z) / dz;
  return [x + t * dx, y + t * dy];
}

function launch(cfg, qx, qy) {
  let dx = 0;
  let dy = 0;
  let dz = 0;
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
  return { x: qx - t * dx, y: qy - t * dy, z: ZL, dx: dx, dy: dy, dz: dz };
}

export function aimedRay(sys, w, cfg, px, py) {
  const surf = sys.surf;
  const tx = px * sys.rs;
  const ty = py * sys.rs;
  let zs = 0;
  for (let i = 0; i < surf.length; i++) {
    if (i === sys.stopI) zs = surf[i].z;
  }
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
  let hasPrev = false;
  let prevQx = 0;
  let prevQy = 0;
  let prevX = 0;
  let prevY = 0;
  let lastRay = traceRay(sys, w, launch(cfg, qx, qy), sys.stopI, true);
  for (let k = 0; k < 12; k++) {
    const r = traceRay(sys, w, launch(cfg, qx, qy), sys.stopI, true);
    lastRay = r;
    if (!r.ok) return { found: false, ray: r };
    const rx = r.x;
    const ry = r.y;
    const ex = tx - rx;
    const ey = ty - ry;
    if (Math.abs(ex) < 1e-6 && Math.abs(ey) < 1e-6) return { found: true, ray: traceRay(sys, w, launch(cfg, qx, qy), -1, false) };
    if (hasPrev) {
      const gx = Math.abs(qx - prevQx) > 1e-12 ? (rx - prevX) / (qx - prevQx) : sx;
      const gy = Math.abs(qy - prevQy) > 1e-12 ? (ry - prevY) / (qy - prevQy) : sy;
      if (gx > 0.05 && gx < 20) sx = gx;
      if (gy > 0.05 && gy < 20) sy = gy;
    }
    hasPrev = true;
    prevQx = qx;
    prevQy = qy;
    prevX = rx;
    prevY = ry;
    qx += ex / sx;
    qy += ey / sy;
  }
  return { found: false, ray: lastRay };
}

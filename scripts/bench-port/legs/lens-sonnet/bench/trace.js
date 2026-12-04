const ZL = -12;

function traced(ok, blocked, at, x, y, z, dx, dy, dz, pts) {
  return { ok, blocked, at, x, y, z, dx, dy, dz, pts };
}

export function traceRay(sys, w, ray, upTo, noClip) {
  let { x, y, z, dx, dy, dz } = ray;
  const pts = [[z, y]];
  const last = upTo < 0 ? sys.surf.length - 1 : upTo;
  const surf = sys.surf;
  let n = 1;
  for (let i = 0; i < surf.length; i++) {
    if (i > last) break;
    const s = surf[i];
    const lz = z - s.z;
    let t = 0;
    if (s.c === 0) {
      if (dz < 1e-9) return traced(false, false, null, null, null, null, null, null, null, pts);
      t = -lz / dz;
    } else {
      const b = x * dx + y * dy + lz * dz - s.r * dz;
      const c = x * x + y * y + lz * lz - 2 * s.r * lz;
      const disc = b * b - c;
      if (disc < 0) return traced(false, false, null, null, null, null, null, null, null, pts);
      t = -b - Math.sign(s.r) * Math.sqrt(disc);
    }
    if (t < -1e-6) return traced(false, false, null, null, null, null, null, null, null, pts);
    x += t * dx;
    y += t * dy;
    z += t * dz;
    pts.push([z, y]);
    const lim = s.stop ? sys.rs : s.semi;
    if (!noClip && x * x + y * y > lim * lim * 1.000001) return traced(true, true, i, null, null, null, null, null, null, pts);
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
      if (k < 0) return traced(false, true, i, null, null, null, null, null, null, pts);
      const f = eta * cosi - Math.sqrt(k);
      dx = eta * dx + f * nx;
      dy = eta * dy + f * ny;
      dz = eta * dz + f * nz;
      n = n2;
    }
  }
  return traced(true, false, null, x, y, z, dx, dy, dz, pts);
}

export function atPlane(ray, zPlane) {
  const t = (zPlane - ray.z) / ray.dz;
  return [ray.x + t * ray.dx, ray.y + t * ray.dy];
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
  return { x: qx - t * dx, y: qy - t * dy, z: ZL, dx, dy, dz };
}

function aim(sys, w, cfg, px, py) {
  const tx = px * sys.rs;
  const ty = py * sys.rs;
  const stop = sys.surf[sys.stopI];
  if (stop == null) return null;
  const zs = stop.z;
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
  let pqx = 0;
  let pqy = 0;
  let prx = 0;
  let pry = 0;
  for (let k = 0; k < 12; k++) {
    const r = traceRay(sys, w, launch(cfg, qx, qy), sys.stopI, true);
    if (!r.ok) return null;
    const rx = r.x ?? 0;
    const ry = r.y ?? 0;
    const ex = tx - rx;
    const ey = ty - ry;
    if (Math.abs(ex) < 1e-6 && Math.abs(ey) < 1e-6) return traceRay(sys, w, launch(cfg, qx, qy), -1, false);
    if (hasPrev) {
      const gx = Math.abs(qx - pqx) > 1e-12 ? (rx - prx) / (qx - pqx) : sx;
      const gy = Math.abs(qy - pqy) > 1e-12 ? (ry - pry) / (qy - pqy) : sy;
      if (gx > 0.05 && gx < 20) sx = gx;
      if (gy > 0.05 && gy < 20) sy = gy;
    }
    hasPrev = true;
    pqx = qx;
    pqy = qy;
    prx = rx;
    pry = ry;
    qx += ex / sx;
    qy += ey / sy;
  }
  return null;
}

export function aimedRay(sys, w, cfg, px, py) {
  return aim(sys, w, cfg, px, py);
}

function noTrace() {
  const pts = [];
  pts.push([0, 0]);
  return traced(false, false, null, null, null, null, null, null, null, pts);
}

// For the proposed signature only: opt(record holding a built list) is refused at the boundary, a record field is not.
export function aimedRayFound(sys, w, cfg, px, py) {
  const r = aim(sys, w, cfg, px, py);
  if (r == null) return { found: false, trace: noTrace() };
  return { found: true, trace: r };
}

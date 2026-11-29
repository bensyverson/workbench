// The camera's trace: three-dimensional rays through spherical surfaces onto a flat film. z runs along the axis from
// the first surface's vertex toward the film, x is right and y is up seen from the scene toward the film; millimetres.

const D = 587.6, F = 486.1, C = 656.3;

// The index after a surface at a wavelength: n = A + B / lambda^2 from nd and the Abbe number; abbe 0: no dispersion.
export function indexAt(nd, vd, lambda) {
  if (vd === 0) return nd;
  const B = (nd - 1) / (vd * (1 / (F * F) - 1 / (C * C)));
  return nd - B / (D * D) + B / (lambda * lambda);
}

export function prescription(lens, lambda) {
  let z = 0;
  return lens.map((s) => {
    const out = { z, radius: s.radius, semi: s.semi, n: indexAt(s.index, s.abbe, lambda) };
    z += s.thickness;
    return out;
  });
}

// Traces one ray from (px, py, pz) along the unit vector (dx, dy, dz). Writes where it meets the plane z = filmZ
// into hit[0], hit[1] and gives true, or gives false when an opening or total reflection stops it.
export function trace(surfaces, filmZ, px, py, pz, dx, dy, dz, hit) {
  let n = 1;
  for (let i = 0; i < surfaces.length; i++) {
    const s = surfaces[i];
    let t, nx = 0, ny = 0, nz = 1;
    if (s.radius === 0) {
      t = (s.z - pz) / dz;
    } else {
      const ox = px, oy = py, oz = pz - (s.z + s.radius);
      const b = ox * dx + oy * dy + oz * dz;
      const q = b * b - (ox * ox + oy * oy + oz * oz - s.radius * s.radius);
      if (q < 0) return false;
      t = -b - Math.sign(s.radius) * Math.sqrt(q);
    }
    px += t * dx; py += t * dy; pz += t * dz;
    if (px * px + py * py > s.semi * s.semi) return false;
    if (s.radius !== 0) {
      nx = -px / s.radius; ny = -py / s.radius; nz = (s.z + s.radius - pz) / s.radius;
    }
    if (s.n !== n) {
      const mu = n / s.n;
      const ci = dx * nx + dy * ny + dz * nz;
      const k = 1 - mu * mu * (1 - ci * ci);
      if (k < 0) return false;
      const g = Math.sqrt(k) - mu * ci;
      dx = mu * dx + g * nx; dy = mu * dy + g * ny; dz = mu * dz + g * nz;
      n = s.n;
    }
  }
  if (!(dz > 0)) return false;
  const t = (filmZ - pz) / dz;
  hit[0] = px + t * dx;
  hit[1] = py + t * dy;
  return true;
}

// The box on the plane z = 0 that holds the rays from these points that get through, found by a coarse probe.
export function pupilBox(surfaces, filmZ, points) {
  const reach = surfaces[0].semi * 1.2, n = 64, cell = 2 * reach / n, hit = [0, 0];
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (const [sx, sy, sz] of points) {
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        const u = -reach + (i + 0.5) * cell, v = -reach + (j + 0.5) * cell;
        const r = Math.hypot(u - sx, v - sy, sz);
        if (!trace(surfaces, filmZ, sx, sy, sz, (u - sx) / r, (v - sy) / r, -sz / r, hit)) continue;
        x0 = Math.min(x0, u); x1 = Math.max(x1, u); y0 = Math.min(y0, v); y1 = Math.max(y1, v);
      }
    }
  }
  return x0 > x1 ? null : { x0: x0 - cell, x1: x1 + cell, y0: y0 - cell, y1: y1 + cell };
}

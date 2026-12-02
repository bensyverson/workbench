// The optics: paraxial EFL/BFL and an exact meridional ray trace. Pure functions.

export function catalogOf(files) {
  const f = files.glasses;
  const c = f.glasses ?? (f.value && f.value.glasses) ?? (f.json && f.json.glasses);
  return c;
}

// surfaces: [{ radius, t, glass, size, stop }]; glass is the medium AFTER the surface.
export function build(surface, catalog) {
  const out = [];
  let z = 0;
  let error = "";
  for (let i = 0; i < surface.length; i++) {
    const s = surface[i];
    let nd = 1;
    let vd = 0;
    if (s.glass !== "air") {
      const g = catalog[s.glass];
      if (g === undefined) {
        error = `glass ${s.glass} is not in the catalog`;
        nd = 1.5;
        vd = 60;
      } else {
        nd = g.nd;
        vd = g.vd;
      }
    }
    out.push({ z, r: s.radius, semi: s.size, nd, vd, stop: s.stop === true, glass: s.glass, stopSemi: s.size, t: s.t ?? 0 });
    z += s.t ?? 0;
  }
  return { surfaces: out, error };
}

export function paraxial(surfaces) {
  let y = 1;
  let u = 0;
  let n = 1;
  for (let i = 0; i < surfaces.length; i++) {
    const s = surfaces[i];
    const c = s.r === 0 ? 0 : 1 / s.r;
    u = (n * u - y * (s.nd - n) * c) / s.nd;
    n = s.nd;
    if (i < surfaces.length - 1) y += s.t * u;
  }
  if (u === 0) return { efl: 1e9, bfl: 1e9 };
  return { efl: -1 / u, bfl: -y / u };
}

// One ray from (z0, y0) in direction (dz, dy). Returns the polyline to z = imageZ, and whether it was clipped.
export function trace(surfaces, z0, y0, dz0, dy0, imageZ, stopScale) {
  const pts = [[z0, y0]];
  let pz = z0;
  let py = y0;
  let dz = dz0;
  let dy = dy0;
  let n = 1;
  for (let i = 0; i < surfaces.length; i++) {
    const s = surfaces[i];
    let t;
    if (s.r === 0) {
      t = (s.z - pz) / dz;
    } else {
      const cz = s.z + s.r;
      const oz = pz - cz;
      const oy = py;
      const b = dz * oz + dy * oy;
      const cc = oz * oz + oy * oy - s.r * s.r;
      const disc = b * b - cc;
      if (disc < 0) return { pts, clipped: true, y: 0, ok: false };
      t = -b - Math.sign(s.r) * Math.sqrt(disc);
    }
    pz += t * dz;
    py += t * dy;
    const lim = s.stop ? s.stopSemi * stopScale : s.semi;
    if (Math.abs(py) > lim) {
      pts.push([pz, py]);
      return { pts, clipped: true, y: 0, ok: false };
    }
    pts.push([pz, py]);
    if (s.nd !== n) {
      let nz;
      let ny;
      if (s.r === 0) {
        nz = -1;
        ny = 0;
      } else {
        const cz = s.z + s.r;
        nz = (pz - cz) / s.r;
        ny = py / s.r;
      }
      const cosi = -(dz * nz + dy * ny);
      const eta = n / s.nd;
      const k = 1 - eta * eta * (1 - cosi * cosi);
      if (k < 0) return { pts, clipped: true, y: 0, ok: false };
      const f = eta * cosi - Math.sqrt(k);
      dz = eta * dz + f * nz;
      dy = eta * dy + f * ny;
      n = s.nd;
    }
  }
  const t = (imageZ - pz) / dz;
  const iy = py + t * dy;
  pts.push([imageZ, iy]);
  return { pts, clipped: false, y: iy, ok: true };
}

export function solve(surface, catalog, params, ctl, nrays, maxPts) {
  const { surfaces, error } = build(surface, catalog);
  const { efl, bfl } = paraxial(surfaces);
  const last = surfaces[surfaces.length - 1];
  const imageZ = last.z + bfl;
  const fDesign = params.fnumber ?? 2;
  const fEff = ctl > 0 ? ctl : fDesign;
  const stopScale = fDesign / fEff;
  const pupil = Math.abs(efl) / (2 * fEff);
  const sensor = params.sensor ?? 43.27;
  const fieldRad = Math.atan(sensor / 2 / Math.abs(efl));
  const stopI = surfaces.findIndex((s) => s.stop);
  const stopZ = stopI >= 0 ? surfaces[stopI].z : 0;
  const tanF = Math.tan(fieldRad);
  const cosF = Math.cos(fieldRad);
  const sinF = Math.sin(fieldRad);
  const rays = [];
  const m = Math.max(1, nrays);
  for (let k = 0; k < m; k++) {
    const h = m === 1 ? 0 : -pupil + (2 * pupil * k) / (m - 1);
    const a = trace(surfaces, -10, h, 1, 0, imageZ, stopScale);
    rays.push({ field: false, clipped: a.clipped, pts: a.pts.slice(0, maxPts) });
  }
  const y0 = -stopZ * tanF - 10 * tanF;
  for (let k = 0; k < m; k++) {
    const h = m === 1 ? 0 : -pupil + (2 * pupil * k) / (m - 1);
    const f = trace(surfaces, -10, y0 + h / cosF, cosF, sinF, imageZ, stopScale);
    rays.push({ field: true, clipped: f.clipped, pts: f.pts.slice(0, maxPts) });
  }
  // ray fans at the paraxial image plane
  const N = 41;
  const chiefF = trace(surfaces, -10, y0, cosF, sinF, imageZ, stopScale);
  const fanAxial = [];
  const fanField = [];
  let ymax = 0;
  for (let k = 0; k < N; k++) {
    const h = -pupil + (2 * pupil * k) / (N - 1);
    const a = trace(surfaces, -10, h, 1, 0, imageZ, stopScale);
    if (a.ok) {
      fanAxial.push([h, a.y]);
      ymax = Math.max(ymax, Math.abs(a.y));
    }
    const f = trace(surfaces, -10, y0 + h / cosF, cosF, sinF, imageZ, stopScale);
    if (f.ok && chiefF.ok) {
      fanField.push([h, f.y - chiefF.y]);
      ymax = Math.max(ymax, Math.abs(f.y - chiefF.y));
    }
  }
  return {
    surfaces, error, efl, bfl, imageZ, fEff, stopScale,
    fieldDeg: (fieldRad * 180) / Math.PI,
    imageHalf: sensor / 2,
    hmax: pupil, ymax: ymax > 0 ? ymax : 1e-3,
    rays, fanAxial, fanField,
  };
}

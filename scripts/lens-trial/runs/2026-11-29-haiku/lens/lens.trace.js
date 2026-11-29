// The trace. Plain JavaScript, called by the runtime at init and when a control
// moves. It reads a built lens (its surfaces, in order) and the glass table,
// and returns the run's state: the paraxial EFL and BFL, the rays that reach the
// image plane, each glass element's outline, the marks, and the grips.
//
// Conventions: a surface's radius is positive when its center is on the image
// side; its thickness runs to the next surface; glass is the medium after it.
// Lengths in mm. The object is at infinity. The f-number sets the entrance beam:
// a radius of f / 2N from the effective focal length, at the first surface. The
// stop clips it at its published size, scaled by designF / fNumber, so the stop
// opens and closes with the f-number from the design point (designF, the
// f-number the Program was built at, whose published sizes hold).

const SAMPLES = 21;          // points along one surface's arc
const FAN = [-1, -0.5, 0, 0.5, 1];  // pupil heights of a fan, as fractions of the aperture

export // a polyline as one segment per pair of points, the shape a Draw line takes
function pushSegs(out, pts) {
  for (let k = 0; k + 1 < pts.length; k++) {
    out.push({ ax: pts[k][0], ay: pts[k][1], bx: pts[k + 1][0], by: pts[k + 1][1] });
  }
}

export function glassIndex(glasses, code) {
  if (code === "air") return 1;
  const g = glasses.glasses[code];
  if (g === undefined) throw new Error("lens: glass " + code + " is not in glasses.json");
  return g.nd;
}

// The height-y point of a surface at vertex zv with radius R (flat when R is undefined).
function sagAt(zv, R, y) {
  if (R === undefined) return zv;
  const lim = 0.999 * Math.abs(R);
  const yy = Math.max(-lim, Math.min(lim, y));
  return zv + R - Math.sign(R) * Math.sqrt(R * R - yy * yy);
}

// Where a ray (p, d) first meets the surface at zv with radius R; null if it misses.
function hitSurface(p, d, zv, R) {
  if (R === undefined) {
    if (d[0] <= 0) return null;
    const s = (zv - p[0]) / d[0];
    if (s < 0) return null;
    return [zv, p[1] + s * d[1]];
  }
  const cx = zv + R;
  const fx = p[0] - cx;
  const fy = p[1];
  const b = fx * d[0] + fy * d[1];
  const c = fx * fx + fy * fy - R * R;
  const disc = b * b - c;
  if (disc < 0) return null;
  const root = Math.sqrt(disc);
  // of the two crossings, the one nearest the vertex is the cap the ray meets
  const s1 = -b - root;
  const s2 = -b + root;
  let s = null;
  for (const cand of [s1, s2]) {
    if (cand < 0) continue;
    if (s === null || Math.abs(p[0] + cand * d[0] - zv) < Math.abs(p[0] + s * d[0] - zv)) s = cand;
  }
  if (s === null) return null;
  return [p[0] + s * d[0], p[1] + s * d[1]];
}

// Refract direction d at hit (on surface with radius R) from index n1 into n2. null on total internal reflection.
function refract(d, hit, zv, R, n1, n2) {
  let N;
  if (R === undefined) N = [1, 0];
  else N = [(hit[0] - (zv + R)) / R, hit[1] / R];
  if (d[0] * N[0] + d[1] * N[1] > 0) N = [-N[0], -N[1]];
  const eta = n1 / n2;
  const cosI = -(d[0] * N[0] + d[1] * N[1]);
  const sin2T = eta * eta * (1 - cosI * cosI);
  if (sin2T > 1) return null;
  const cosT = Math.sqrt(1 - sin2T);
  const k = eta * cosI - cosT;
  const out = [eta * d[0] + k * N[0], eta * d[1] + k * N[1]];
  const len = Math.sqrt(out[0] * out[0] + out[1] * out[1]);
  return [out[0] / len, out[1] / len];
}

// The paraxial trace: EFL and BFL from the reduced heights and angles.
function paraxial(S, nIn, nOut, thick) {
  const n = S.length;
  let y = 1;
  let nu = 0;
  let lastY = 1;
  let lastU = 0;
  for (let i = 0; i < n; i++) {
    const phi = S[i].radius === undefined ? 0 : (nOut[i] - nIn[i]) / S[i].radius;
    nu = nu - y * phi;
    const u = nu / nOut[i];
    if (i === n - 1) {
      lastY = y;
      lastU = u;
    } else {
      y = y + thick[i] * u;
    }
  }
  return { efl: -1 / lastU, bfl: -lastY / lastU };
}

export function traceLens(record, glasses, fNumber, fieldAngle, imageHeight, designF) {
  const S = record.surface;
  const n = S.length;
  const z = [];
  const thick = [];
  const nIn = [];
  const nOut = [];
  let zv = 0;
  let nPrev = 1;
  let stopIndex = -1;
  for (let i = 0; i < n; i++) {
    z.push(zv);
    nIn.push(nPrev);
    nOut.push(glassIndex(glasses, S[i].glass));
    thick.push(S[i].thickness === undefined ? 0 : S[i].thickness);
    if (S[i].stop === true) stopIndex = i;
    zv = zv + thick[i];
    nPrev = nOut[i];
  }
  if (stopIndex < 0) throw new Error("lens: no surface is marked stop: true");

  const px = paraxial(S, nIn, nOut, thick);
  const aperture = px.efl / (2 * fNumber);
  const zImg = z[n - 1] + px.bfl;
  const zStop = z[stopIndex];
  const stopHalf = S[stopIndex].size * designF / fNumber;

  // each surface's clear half-height; the stop's is its scaled size
  const size = [];
  for (let i = 0; i < n; i++) size.push(i === stopIndex ? stopHalf : S[i].size);

  // rays: from an object at infinity, at each field angle, across the pupil
  const z0 = z[0] - 40;
  const rays = [];
  for (const angle of [0, fieldAngle]) {
    const th = angle * Math.PI / 180;
    const d = [Math.cos(th), Math.sin(th)];
    const yChief = -(zStop - z0) * Math.tan(th);
    for (const f of FAN) {
      const pts = [[z0, yChief + f * aperture]];
      let p = pts[0];
      let dir = d;
      let reached = true;
      for (let i = 0; i < n && reached; i++) {
        const hit = hitSurface(p, dir, z[i], S[i].radius);
        if (hit === null || Math.abs(hit[1]) > size[i]) { reached = false; break; }
        pts.push(hit);
        const next = refract(dir, hit, z[i], S[i].radius, nIn[i], nOut[i]);
        if (next === null) { reached = false; break; }
        p = hit;
        dir = next;
      }
      if (reached) {
        if (dir[0] <= 0) reached = false;
        else {
          const s = (zImg - p[0]) / dir[0];
          pts.push([zImg, p[1] + s * dir[1]]);
        }
      }
      if (reached) pushSegs(rays, pts);
    }
  }

  // each glass element: its front surface, then its back surface back to the front
  const elems = [];
  for (let i = 0; i + 1 < n; i++) {
    if (S[i].glass === "air") continue;
    const pts = [];
    const hf = size[i];
    const hb = size[i + 1];
    for (let k = 0; k < SAMPLES; k++) {
      const y = -hf + 2 * hf * k / (SAMPLES - 1);
      pts.push([sagAt(z[i], S[i].radius, y), y]);
    }
    for (let k = SAMPLES - 1; k >= 0; k--) {
      const y = -hb + 2 * hb * k / (SAMPLES - 1);
      pts.push([sagAt(z[i + 1], S[i + 1].radius, y), y]);
    }
    pts.push(pts[0]);
    pushSegs(elems, pts);
  }

  const marks = [];
  pushSegs(marks, [[z0 + 5, 0], [zImg + 5, 0]]);
  pushSegs(marks, [[zImg, -imageHeight / 2], [zImg, imageHeight / 2]]);
  pushSegs(marks, [[zStop, -stopHalf - 4], [zStop, -stopHalf]]);
  pushSegs(marks, [[zStop, stopHalf], [zStop, stopHalf + 4]]);

  // grips: a curved surface's rim; dragging it radially changes its radius
  const grips = [];
  for (let i = 0; i < n; i++) {
    const R = S[i].radius;
    if (R === undefined) continue;
    const rim = [sagAt(z[i], R, size[i]), size[i]];
    const c = [z[i] + R, 0];
    const a = [(rim[0] - c[0]) / R, (rim[1] - c[1]) / R];
    grips.push({ x: rim[0], y: rim[1], ux: a[0], uy: a[1], addr: record.name + ".surface#" + i + ":0.radius" });
  }

  return {
    efl: px.efl,
    bfl: px.bfl,
    fNumber: fNumber,
    fieldAngle: fieldAngle,
    imageHeight: imageHeight,
    designF: designF,
    elems: elems,
    rays: rays,
    marks: marks,
    grips: grips,
  };
}

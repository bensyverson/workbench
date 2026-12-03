export const WIDE = 64;
export const HIGH = 48;
const SAMPLES = 128;
const GOLDEN = Math.PI * (3 - Math.sqrt(5));

// For each sample: a spot inside the cell, and a spot on the unit disc of the blur.
const OFFSETS = Array.from({ length: SAMPLES }, (_, i) => {
  const r = Math.sqrt((i + 0.5) / SAMPLES);
  return {
    px: ((i * 0.7548776662) % 1) - 0.5,
    py: ((i * 0.5698402909) % 1) - 0.5,
    dx: r * Math.cos(i * GOLDEN),
    dy: r * Math.sin(i * GOLDEN),
  };
});

export function camera(lens, eye) {
  const f = Math.max(1, lens.focal);
  const s = Math.max(f * 1.5, lens.focus * 1000);
  const image = (f * s) / (s - f);
  const cellsPerMm = WIDE / Math.max(1, lens.sensor);
  return {
    eye,
    scale: image * cellsPerMm,
    // blur disc diameter in cells for a thing at depth d meters
    blur: (d) => (((f / Math.max(0.7, lens.aperture)) * f) / (s - f)) * (Math.abs(d * 1000 - s) / (d * 1000)) * cellsPerMm,
    // depths whose blur is at most one cell; far is -1 when it reaches infinity
    limits: () => {
      const k = (((f / Math.max(0.7, lens.aperture)) * f) / (s - f)) * cellsPerMm;
      const near = s / (1 + 1 / k) / 1000;
      const far = k > 1 ? s / (1 - 1 / k) / 1000 : -1;
      return { near, far };
    },
  };
}

const linear = (hex) => [1, 3, 5].map((i) => (parseInt(hex.slice(i, i + 2), 16) / 255) ** 2.2);

export function project(cam, shape) {
  return {
    u: WIDE / 2 + (cam.scale * shape.x) / shape.z,
    v: HIGH / 2 - (cam.scale * (shape.y - cam.eye)) / shape.z,
    r: (cam.scale * shape.size) / 2 / shape.z,
  };
}

// Where the point (a, b), in units of the half size and with b downward, falls in a shape's outline.
function inside(kind, a, b) {
  if (kind === "card") return Math.abs(a) <= 1 && Math.abs(b) <= 1;
  if (kind === "cone") return b <= 1 && b >= -1 && Math.abs(a) <= (b + 1) / 2;
  return a * a + b * b <= 1;
}

function paint(kind, base, a, b) {
  if (kind === "lamp") return [base[0] * 9, base[1] * 9, base[2] * 9];
  let k = 1;
  if (kind === "ball") {
    const n = Math.sqrt(Math.max(0, 1 - a * a - b * b));
    k = 0.2 + 0.9 * Math.max(0, -0.5 * a - 0.6 * b + 0.65 * n);
    if (Math.abs(b - 0.15 * a) < 0.14) k *= 0.35;
  } else if (kind === "card") {
    k = (Math.floor((a + 1) * 2.5) + Math.floor((b + 1) * 2.5)) % 2 === 0 ? 1.1 : 0.18;
  } else {
    k = Math.floor((b + 1) * 3) % 2 === 0 ? 1 : 0.3;
  }
  return [base[0] * k, base[1] * k, base[2] * k];
}

// The floor (checkered, half-meter tiles) and the backdrop (a wall of dim panels).
function world(cam, backdrop, u, v) {
  const ry = (v - HIGH / 2) / cam.scale;
  const rx = (u - WIDE / 2) / cam.scale;
  if (ry > 0 && cam.eye / ry < backdrop) {
    const d = cam.eye / ry;
    const odd = (Math.floor(rx * d * 4) + Math.floor(d * 4)) & 1;
    const haze = 1 / (1 + d * 0.06);
    return odd ? [0.32 * haze, 0.27 * haze, 0.2 * haze] : [0.06 * haze, 0.055 * haze, 0.05 * haze];
  }
  const x = rx * backdrop;
  const y = cam.eye - ry * backdrop;
  const panel = (Math.floor(x / 0.6) & 1) === 0;
  const rail = Math.abs((((y % 0.8) + 0.8) % 0.8) - 0.4) < 0.035;
  const k = rail ? 0.2 : panel ? 0.07 : 0.025;
  return [k * 0.6, k * 0.85, k * 1.3];
}

const hex2 = (v) => Math.round(Math.min(1, Math.max(0, v)) ** (1 / 2.2) * 255).toString(16).padStart(2, "0");

export function photograph(shapes, lens, eye, backdrop) {
  const cam = camera(lens, eye);
  const layers = [...shapes]
    .filter((s) => s.z < backdrop)
    .sort((a, b) => b.z - a.z)
    .map((s) => ({ kind: s.kind, base: linear(s.color), ...project(cam, s), radius: cam.blur(s.z) / 2 }));
  const rows = [];
  for (let j = 0; j < HIGH; j++) {
    let row = "";
    for (let i = 0; i < WIDE; i++) {
      const cu = i + 0.5;
      const cv = j + 0.5;
      const ry = (cv - HIGH / 2) / cam.scale;
      const depth = ry > 0 ? Math.min(backdrop, cam.eye / ry) : backdrop;
      const soft = Math.min(24, cam.blur(depth) / 2);
      const color = [0, 0, 0];
      for (const o of OFFSETS) {
        const c = world(cam, backdrop, cu + o.px + o.dx * soft, cv + o.py + o.dy * soft);
        for (let n = 0; n < 3; n++) color[n] += c[n] / SAMPLES;
      }
      for (const l of layers) {
        const reach = l.r * 1.5 + l.radius + 1;
        if (Math.abs(cu - l.u) > reach || Math.abs(cv - l.v) > reach || l.r <= 0) continue;
        let hits = 0;
        const sum = [0, 0, 0];
        for (const o of OFFSETS) {
          const a = (cu + o.px + o.dx * l.radius - l.u) / l.r;
          const b = (cv + o.py + o.dy * l.radius - l.v) / l.r;
          if (!inside(l.kind, a, b)) continue;
          hits++;
          const c = paint(l.kind, l.base, a, b);
          for (let n = 0; n < 3; n++) sum[n] += c[n];
        }
        if (!hits) continue;
        for (let n = 0; n < 3; n++) color[n] = color[n] * (1 - hits / SAMPLES) + sum[n] / SAMPLES;
      }
      row += hex2(color[0]) + hex2(color[1]) + hex2(color[2]);
    }
    rows.push(row);
  }
  return rows;
}

// The depth in meters of what is at a picture cell: the nearest shape there, else the floor or backdrop.
export function depthAt(shapes, lens, eye, backdrop, u, v) {
  const cam = camera(lens, eye);
  for (const s of [...shapes].sort((a, b) => a.z - b.z)) {
    const p = project(cam, s);
    const r = Math.max(p.r, 1.5);
    if (inside(s.kind, (u - p.u) / r, (v - p.v) / r)) return s.z;
  }
  const ry = (v - HIGH / 2) / cam.scale;
  return ry > 0 ? Math.min(backdrop, cam.eye / ry) : backdrop;
}

export function textPicture(s) {
  const shades = " .:-=+*#%@";
  const lines = [];
  for (let j = 1; j < s.rows.length; j += 3) {
    let line = "";
    for (let i = 0; i < WIDE; i += 1) {
      const at = i * 6;
      const row = s.rows[j];
      const lum = (parseInt(row.slice(at, at + 2), 16) + parseInt(row.slice(at + 2, at + 4), 16) + parseInt(row.slice(at + 4, at + 6), 16)) / 765;
      line += shades[Math.min(9, Math.floor(lum * 10))];
    }
    lines.push(line);
  }
  const notes = s.info.map((o) => `${o.id}: blur ${o.blur.toFixed(1)} cells`).join("; ");
  return `${lines.join("\n")}\nfocus ${s.lens.focus.toFixed(2)}m, sharp ${s.near.toFixed(2)}m to ${s.far < 0 ? "infinity" : s.far.toFixed(2) + "m"}\n${notes}`;
}

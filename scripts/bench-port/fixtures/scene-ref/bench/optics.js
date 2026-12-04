// @ts-nocheck: Bench, read by the kit from this text
// The reference renderer. Never given to a leg.

const WIDE = 64;
const HIGH = 48;
const SAMPLES = 128;
const GOLDEN = Math.PI * (3 - Math.sqrt(5));

export const offsets = () => {
  const out = [];
  for (let i = 0; i < SAMPLES; i++) {
    const r = Math.sqrt((i + 0.5) / SAMPLES);
    out.push({ px: ((i * 0.7548776662) % 1) - 0.5, py: ((i * 0.5698402909) % 1) - 0.5, dx: r * Math.cos(i * GOLDEN), dy: r * Math.sin(i * GOLDEN) });
  }
  return out;
};

export const camera = (lens, eye) => {
  const f = Math.max(1, lens.focal);
  const s = Math.max(f * 1.5, lens.focus * 1000);
  const image = (f * s) / (s - f);
  const cellsPerMm = WIDE / Math.max(1, lens.sensor);
  return { eye, scale: image * cellsPerMm };
};

export const blurAt = (lens, d) => {
  const f = Math.max(1, lens.focal);
  const s = Math.max(f * 1.5, lens.focus * 1000);
  const cellsPerMm = WIDE / Math.max(1, lens.sensor);
  return (((f / Math.max(0.7, lens.aperture)) * f) / (s - f)) * (Math.abs(d * 1000 - s) / (d * 1000)) * cellsPerMm;
};

export const project = (cam, shape) => ({
  u: WIDE / 2 + (cam.scale * shape.x) / shape.z,
  v: HIGH / 2 - (cam.scale * (shape.y - cam.eye)) / shape.z,
  r: (cam.scale * shape.size) / 2 / shape.z,
});

const nibble = (c) => (c >= 97 ? c - 87 : c >= 65 ? c - 55 : c - 48);
const channel = (codes, i) => ((nibble(codes[i] ?? 0) * 16 + nibble(codes[i + 1] ?? 0)) / 255) ** 2.2;
const linear = (hex) => { const c = hex.utf16Codes(); return { x: channel(c, 1), y: channel(c, 3), z: channel(c, 5) }; };

const inside = (kind, a, b) => {
  if (kind === "card") return Math.abs(a) <= 1 && Math.abs(b) <= 1;
  if (kind === "cone") return b <= 1 && b >= -1 && Math.abs(a) <= (b + 1) / 2;
  return a * a + b * b <= 1;
};

const paint = (kind, base, a, b) => {
  if (kind === "lamp") return { x: base.x * 9, y: base.y * 9, z: base.z * 9 };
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
  return { x: base.x * k, y: base.y * k, z: base.z * k };
};

const world = (cam, backdrop, u, v) => {
  const ry = (v - HIGH / 2) / cam.scale;
  const rx = (u - WIDE / 2) / cam.scale;
  if (ry > 0 && cam.eye / ry < backdrop) {
    const d = cam.eye / ry;
    const odd = (Math.floor(rx * d * 4) + Math.floor(d * 4)) & 1;
    const haze = 1 / (1 + d * 0.06);
    return odd !== 0 ? { x: 0.32 * haze, y: 0.27 * haze, z: 0.2 * haze } : { x: 0.06 * haze, y: 0.055 * haze, z: 0.05 * haze };
  }
  const x = rx * backdrop;
  const y = cam.eye - ry * backdrop;
  const panel = (Math.floor(x / 0.6) & 1) === 0;
  const rail = Math.abs((((y % 0.8) + 0.8) % 0.8) - 0.4) < 0.035;
  const k = rail ? 0.2 : panel ? 0.07 : 0.025;
  return { x: k * 0.6, y: k * 0.85, z: k * 1.3 };
};

const level = (v) => Math.round(Math.min(1, Math.max(0, v)) ** (1 / 2.2) * 255);

const layersOf = (cam, shapes, lens, backdrop) => {
  const left = [];
  for (const s of shapes) if (s.z < backdrop) left.push(s);
  for (let i = 1; i < left.length; i++) {
    for (let j = i; j > 0; j--) {
      const a = left[j - 1];
      const b = left[j];
      if (a == null || b == null) break;
      if (a.z >= b.z) break;
      left[j - 1] = b;
      left[j] = a;
    }
  }
  const out = [];
  for (const s of left) {
    const p = project(cam, s);
    out.push({ kind: s.kind, base: linear(s.color), u: p.u, v: p.v, r: p.r, radius: blurAt(lens, s.z) / 2 });
  }
  return out;
};

const shade = (cam, layers, offs, lens, backdrop, i, j) => {
  const cu = i + 0.5;
  const cv = j + 0.5;
  const ry = (cv - HIGH / 2) / cam.scale;
  const depth = ry > 0 ? Math.min(backdrop, cam.eye / ry) : backdrop;
  const soft = Math.min(24, blurAt(lens, depth) / 2);
  let r = 0;
  let g = 0;
  let b = 0;
  for (const o of offs) {
    const c = world(cam, backdrop, cu + o.px + o.dx * soft, cv + o.py + o.dy * soft);
    r += c.x / SAMPLES;
    g += c.y / SAMPLES;
    b += c.z / SAMPLES;
  }
  for (const l of layers) {
    const reach = l.r * 1.5 + l.radius + 1;
    if (Math.abs(cu - l.u) > reach || Math.abs(cv - l.v) > reach || l.r <= 0) continue;
    let hits = 0;
    let sr = 0;
    let sg = 0;
    let sb = 0;
    for (const o of offs) {
      const a = (cu + o.px + o.dx * l.radius - l.u) / l.r;
      const q = (cv + o.py + o.dy * l.radius - l.v) / l.r;
      if (!inside(l.kind, a, q)) continue;
      hits++;
      const c = paint(l.kind, l.base, a, q);
      sr += c.x;
      sg += c.y;
      sb += c.z;
    }
    if (hits === 0) continue;
    r = r * (1 - hits / SAMPLES) + sr / SAMPLES;
    g = g * (1 - hits / SAMPLES) + sg / SAMPLES;
    b = b * (1 - hits / SAMPLES) + sb / SAMPLES;
  }
  return [level(r), level(g), level(b)];
};

export const pixelLevels = (shapes, lens, eye, backdrop, i, j) => {
  const cam = camera(lens, eye);
  return shade(cam, layersOf(cam, shapes, lens, backdrop), offsets(), lens, backdrop, i, j);
};

const digit = (n) => (n < 10 ? 48 + n : 87 + n);

export const photograph = (shapes, lens, eye, backdrop) => {
  const cam = camera(lens, eye);
  const layers = layersOf(cam, shapes, lens, backdrop);
  const offs = offsets();
  const rows = [];
  for (let j = 0; j < HIGH; j++) {
    const codes = [];
    for (let i = 0; i < WIDE; i++) {
      for (const v of shade(cam, layers, offs, lens, backdrop, i, j)) {
        codes.push(digit(Math.floor(v / 16)));
        codes.push(digit(v % 16));
      }
    }
    rows.push(fromUtf16Codes(codes, 0));
  }
  return rows;
};

export const limits = (lens) => {
  const f = Math.max(1, lens.focal);
  const s = Math.max(f * 1.5, lens.focus * 1000);
  const k = (((f / Math.max(0.7, lens.aperture)) * f) / (s - f)) * (WIDE / Math.max(1, lens.sensor));
  return { near: s / (1 + 1 / k) / 1000, far: k > 1 ? s / (1 - 1 / k) / 1000 : -1 };
};

// The shapes nearest first: a copy, sorted by insertion, since there is no sort.
const nearest = (shapes) => {
  const left = [];
  for (const s of shapes) left.push(s);
  for (let i = 1; i < left.length; i++) {
    for (let j = i; j > 0; j--) {
      const a = left[j - 1];
      const b = left[j];
      if (a == null || b == null) break;
      if (a.z <= b.z) break;
      left[j - 1] = b;
      left[j] = a;
    }
  }
  return left;
};

export const depthAt = (shapes, lens, eye, backdrop, u, v) => {
  const cam = camera(lens, eye);
  for (const s of nearest(shapes)) {
    const p = project(cam, s);
    const r = Math.max(p.r, 1.5);
    if (inside(s.kind, (u - p.u) / r, (v - p.v) / r)) return s.z;
  }
  const ry = (v - HIGH / 2) / cam.scale;
  return ry > 0 ? Math.min(backdrop, cam.eye / ry) : backdrop;
};

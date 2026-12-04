const WIDE = 64;
const HIGH = 48;

function focalOf(lens) {
  return Math.max(1, lens.focal);
}

function focusDistance(lens) {
  const f = focalOf(lens);
  return Math.max(f * 1.5, lens.focus * 1000);
}

function cellsPerMm(lens) {
  return WIDE / Math.max(1, lens.sensor);
}

// The blur disc's diameter in cells is blurScale(lens) times |d*1000 - s| / (d*1000), for a thing at depth d meters.
function blurScale(lens) {
  const f = focalOf(lens);
  const s = focusDistance(lens);
  return ((f / Math.max(0.7, lens.aperture)) * f) / (s - f) * cellsPerMm(lens);
}

export function camera(lens, eye) {
  const f = focalOf(lens);
  const s = focusDistance(lens);
  const image = (f * s) / (s - f);
  return { eye: eye, scale: image * cellsPerMm(lens) };
}

export function blurAt(lens, d) {
  const s = focusDistance(lens);
  return blurScale(lens) * (Math.abs(d * 1000 - s) / (d * 1000));
}

export function limits(lens) {
  const k = blurScale(lens);
  const s = focusDistance(lens);
  const near = s / (1 + 1 / k) / 1000;
  const far = k > 1 ? s / (1 - 1 / k) / 1000 : -1;
  return { near: near, far: far };
}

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

// The depth in meters of what is at a picture cell: the nearest shape there, else the floor or backdrop.
export function depthAt(shapes, lens, eye, backdrop, u, v) {
  const cam = camera(lens, eye);
  let found = false;
  let nearest = 0;
  for (let i = 0; i < shapes.length; i++) {
    const s = shapes[i];
    const p = project(cam, s);
    const r = Math.max(p.r, 1.5);
    if (inside(s.kind, (u - p.u) / r, (v - p.v) / r)) {
      if (!found || s.z < nearest) {
        nearest = s.z;
        found = true;
      }
    }
  }
  if (found) return nearest;
  const ry = (v - HIGH / 2) / cam.scale;
  return ry > 0 ? Math.min(backdrop, cam.eye / ry) : backdrop;
}

const SAMPLES = 128;
const GOLDEN = Math.PI * (3 - Math.sqrt(5));

// For sample i: a spot inside the cell, and a spot on the unit disc of the blur.
function sampleAt(i) {
  const r = Math.sqrt((i + 0.5) / SAMPLES);
  return {
    px: ((i * 0.7548776662) % 1) - 0.5,
    py: ((i * 0.5698402909) % 1) - 0.5,
    dx: r * Math.cos(i * GOLDEN),
    dy: r * Math.sin(i * GOLDEN),
  };
}

function hexValue(code) {
  if (code >= 97) return code - 87;
  if (code >= 65) return code - 55;
  return code - 48;
}

// One channel of a color "#rrggbb", as linear light: the original's linear(hex).
function channelOf(codes, n) {
  const hi = codes[2 * n + 1] ?? NaN;
  const lo = codes[2 * n + 2] ?? NaN;
  return ((16 * hexValue(hi) + hexValue(lo)) / 255) ** 2.2;
}

function linearOf(hex) {
  const codes = hex.utf16Codes();
  return { r: channelOf(codes, 0), g: channelOf(codes, 1), b: channelOf(codes, 2) };
}

// The floor (checkered, half-meter tiles) and the backdrop (a wall of dim panels), as a color.
function worldColor(cam, backdrop, u, v) {
  const ry = (v - HIGH / 2) / cam.scale;
  const rx = (u - WIDE / 2) / cam.scale;
  if (ry > 0 && cam.eye / ry < backdrop) {
    const d = cam.eye / ry;
    const odd = ((Math.floor(rx * d * 4) + Math.floor(d * 4)) & 1) === 1;
    const haze = 1 / (1 + d * 0.06);
    return odd
      ? { r: 0.32 * haze, g: 0.27 * haze, b: 0.2 * haze }
      : { r: 0.06 * haze, g: 0.055 * haze, b: 0.05 * haze };
  }
  const x = rx * backdrop;
  const y = cam.eye - ry * backdrop;
  const panel = (Math.floor(x / 0.6) & 1) === 0;
  const rail = Math.abs((((y % 0.8) + 0.8) % 0.8) - 0.4) < 0.035;
  const k = rail ? 0.2 : panel ? 0.07 : 0.025;
  return { r: k * 0.6, g: k * 0.85, b: k * 1.3 };
}

function paint(kind, base, a, b) {
  if (kind === "lamp") return { r: base.r * 9, g: base.g * 9, b: base.b * 9 };
  let k = 1;
  if (kind === "ball") {
    const n = Math.sqrt(Math.max(0, 1 - a * a - b * b));
    k = 0.2 + 0.9 * Math.max(0, -0.5 * a - 0.6 * b + 0.65 * n);
    if (Math.abs(b - 0.15 * a) < 0.14) k = k * 0.35;
  } else if (kind === "card") {
    k = (Math.floor((a + 1) * 2.5) + Math.floor((b + 1) * 2.5)) % 2 === 0 ? 1.1 : 0.18;
  } else {
    k = Math.floor((b + 1) * 3) % 2 === 0 ? 1 : 0.3;
  }
  return { r: base.r * k, g: base.g * k, b: base.b * k };
}

// The drawn shapes, farthest first, as the original sorts them: ties keep the order given.
function layersOf(shapes, lens, eye, backdrop) {
  const cam = camera(lens, eye);
  const ranks = [];
  for (let i = 0; i < shapes.length; i++) {
    const s = shapes[i];
    let rank = -1;
    if (s.z < backdrop) {
      rank = 0;
      for (let j = 0; j < shapes.length; j++) {
        const t = shapes[j];
        if (t.z < backdrop && (t.z > s.z || (t.z === s.z && j < i))) rank++;
      }
    }
    ranks.push(rank);
  }
  const layers = [];
  for (let r = 0; r < shapes.length; r++) {
    for (let i = 0; i < shapes.length; i++) {
      if ((ranks[i] ?? -1) === r) {
        const s = shapes[i];
        const p = project(cam, s);
        layers.push({ kind: s.kind, base: linearOf(s.color), u: p.u, v: p.v, r: p.r, radius: blurAt(lens, s.z) / 2 });
      }
    }
  }
  return layers;
}

// The linear color of one picture cell, centre (cu, cv).
function colorAt(cam, lens, layers, backdrop, cu, cv) {
  const ry = (cv - HIGH / 2) / cam.scale;
  const depth = ry > 0 ? Math.min(backdrop, cam.eye / ry) : backdrop;
  const soft = Math.min(24, blurAt(lens, depth) / 2);
  let cr = 0;
  let cg = 0;
  let cb = 0;
  for (let k = 0; k < SAMPLES; k++) {
    const o = sampleAt(k);
    const w = worldColor(cam, backdrop, cu + o.px + o.dx * soft, cv + o.py + o.dy * soft);
    cr += w.r / SAMPLES;
    cg += w.g / SAMPLES;
    cb += w.b / SAMPLES;
  }
  for (let l = 0; l < layers.length; l++) {
    const layer = layers[l];
    const reach = layer.r * 1.5 + layer.radius + 1;
    if (Math.abs(cu - layer.u) > reach || Math.abs(cv - layer.v) > reach || layer.r <= 0) continue;
    let hits = 0;
    let sr = 0;
    let sg = 0;
    let sb = 0;
    for (let k = 0; k < SAMPLES; k++) {
      const o = sampleAt(k);
      const a = (cu + o.px + o.dx * layer.radius - layer.u) / layer.r;
      const bb = (cv + o.py + o.dy * layer.radius - layer.v) / layer.r;
      if (!inside(layer.kind, a, bb)) continue;
      hits++;
      const c = paint(layer.kind, layer.base, a, bb);
      sr += c.r;
      sg += c.g;
      sb += c.b;
    }
    if (hits > 0) {
      cr = cr * (1 - hits / SAMPLES) + sr / SAMPLES;
      cg = cg * (1 - hits / SAMPLES) + sg / SAMPLES;
      cb = cb * (1 - hits / SAMPLES) + sb / SAMPLES;
    }
  }
  return { r: cr, g: cg, b: cb };
}

// A linear channel as the whole number 0 to 255 its hex pair writes.
function level(v) {
  return Math.round(Math.min(1, Math.max(0, v)) ** (1 / 2.2) * 255);
}

export function pixelLevels(shapes, lens, eye, backdrop, i, j) {
  const cam = camera(lens, eye);
  const layers = layersOf(shapes, lens, eye, backdrop);
  const c = colorAt(cam, lens, layers, backdrop, i + 0.5, j + 0.5);
  return [level(c.r), level(c.g), level(c.b)];
}

function hexDigit(d) {
  return d < 10 ? 48 + d : 87 + d;
}

function hexPair(n) {
  return fromUtf16Codes([hexDigit(Math.floor(n / 16)), hexDigit(n % 16)], 0, 2);
}

export function photograph(shapes, lens, eye, backdrop) {
  const cam = camera(lens, eye);
  const layers = layersOf(shapes, lens, eye, backdrop);
  const rows = [];
  for (let j = 0; j < HIGH; j++) {
    let row = "";
    for (let i = 0; i < WIDE; i++) {
      const c = colorAt(cam, lens, layers, backdrop, i + 0.5, j + 0.5);
      row = row + hexPair(level(c.r)) + hexPair(level(c.g)) + hexPair(level(c.b));
    }
    rows.push(row);
  }
  return rows;
}

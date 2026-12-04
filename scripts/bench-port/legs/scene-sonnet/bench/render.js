import { WIDE, HIGH, camera, blurAt, project, inside, groundDepth } from "./lens.js";

const SAMPLES = 128;
const GOLDEN = Math.PI * (3 - Math.sqrt(5));
const HEX = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "a", "b", "c", "d", "e", "f"];

// For each sample: a spot inside the cell, and a spot on the unit disc of the blur.
function sampleOffsets() {
  const offsets = [];
  for (let i = 0; i < SAMPLES; i++) {
    const r = Math.sqrt((i + 0.5) / SAMPLES);
    offsets.push({
      px: ((i * 0.7548776662) % 1) - 0.5,
      py: ((i * 0.5698402909) % 1) - 0.5,
      dx: r * Math.cos(i * GOLDEN),
      dy: r * Math.sin(i * GOLDEN),
    });
  }
  return offsets;
}

function hexDigit(code) {
  return code <= 57 ? code - 48 : code <= 70 ? code - 55 : code - 87;
}

function channel(codes, at) {
  return ((hexDigit(codes[at] ?? 48) * 16 + hexDigit(codes[at + 1] ?? 48)) / 255) ** 2.2;
}

// "#rrggbb" as linear light
function linear(hex) {
  const codes = hex.utf16Codes();
  return { r: channel(codes, 1), g: channel(codes, 3), b: channel(codes, 5) };
}

function paint(kind, base, a, b) {
  if (kind === "lamp") return { r: base.r * 9, g: base.g * 9, b: base.b * 9 };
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
  return { r: base.r * k, g: base.g * k, b: base.b * k };
}

// The floor (checkered, half-meter tiles) and the backdrop (a wall of dim panels).
function world(cam, backdrop, u, v) {
  const ry = (v - HIGH / 2) / cam.scale;
  const rx = (u - WIDE / 2) / cam.scale;
  if (ry > 0 && cam.eye / ry < backdrop) {
    const d = cam.eye / ry;
    const odd = (Math.floor(rx * d * 4) + Math.floor(d * 4)) & 1;
    const haze = 1 / (1 + d * 0.06);
    if (odd !== 0) return { r: 0.32 * haze, g: 0.27 * haze, b: 0.2 * haze };
    return { r: 0.06 * haze, g: 0.055 * haze, b: 0.05 * haze };
  }
  const x = rx * backdrop;
  const y = cam.eye - ry * backdrop;
  const panel = (Math.floor(x / 0.6) & 1) === 0;
  const rail = Math.abs((((y % 0.8) + 0.8) % 0.8) - 0.4) < 0.035;
  const k = rail ? 0.2 : panel ? 0.07 : 0.025;
  return { r: k * 0.6, g: k * 0.85, b: k * 1.3 };
}

// The shapes in front of the backdrop, ready to draw, farthest first; equal depths keep their order.
function layersOf(shapes, lens, cam, backdrop) {
  const layers = [];
  for (const s of shapes) {
    if (s.z < backdrop) {
      const p = project(cam, s);
      layers.push({ z: s.z, kind: s.kind, base: linear(s.color), u: p.u, v: p.v, r: p.r, radius: blurAt(lens, s.z) / 2 });
      let k = layers.length - 1;
      while (k > 0) {
        const before = layers[k - 1];
        const here = layers[k];
        if (before == null || here == null || before.z >= here.z) break;
        layers[k - 1] = here;
        layers[k] = before;
        k -= 1;
      }
    }
  }
  return layers;
}

// The linear light of the picture cell at column i of row j.
function shade(layers, offsets, lens, cam, backdrop, i, j) {
  const cu = i + 0.5;
  const cv = j + 0.5;
  const soft = Math.min(24, blurAt(lens, groundDepth(cam, backdrop, cv)) / 2);
  let red = 0;
  let green = 0;
  let blue = 0;
  for (const o of offsets) {
    const c = world(cam, backdrop, cu + o.px + o.dx * soft, cv + o.py + o.dy * soft);
    red += c.r / SAMPLES;
    green += c.g / SAMPLES;
    blue += c.b / SAMPLES;
  }
  for (const l of layers) {
    const reach = l.r * 1.5 + l.radius + 1;
    if (Math.abs(cu - l.u) > reach || Math.abs(cv - l.v) > reach || l.r <= 0) continue;
    let hits = 0;
    let sr = 0;
    let sg = 0;
    let sb = 0;
    for (const o of offsets) {
      const a = (cu + o.px + o.dx * l.radius - l.u) / l.r;
      const b = (cv + o.py + o.dy * l.radius - l.v) / l.r;
      if (!inside(l.kind, a, b)) continue;
      hits++;
      const c = paint(l.kind, l.base, a, b);
      sr += c.r;
      sg += c.g;
      sb += c.b;
    }
    if (hits === 0) continue;
    red = red * (1 - hits / SAMPLES) + sr / SAMPLES;
    green = green * (1 - hits / SAMPLES) + sg / SAMPLES;
    blue = blue * (1 - hits / SAMPLES) + sb / SAMPLES;
  }
  return { r: red, g: green, b: blue };
}

// Linear light as the whole number 0 to 255 shown on screen.
function level(v) {
  return Math.round(Math.min(1, Math.max(0, v)) ** (1 / 2.2) * 255);
}

function hex2(v) {
  const n = level(v);
  return (HEX[Math.floor(n / 16)] ?? "") + (HEX[n % 16] ?? "");
}

function pixelLevels(shapes, lens, eye, backdrop, i, j) {
  const cam = camera(lens, eye);
  const c = shade(layersOf(shapes, lens, cam, backdrop), sampleOffsets(), lens, cam, backdrop, i, j);
  return [level(c.r), level(c.g), level(c.b)];
}

function photograph(shapes, lens, eye, backdrop) {
  const cam = camera(lens, eye);
  const layers = layersOf(shapes, lens, cam, backdrop);
  const offsets = sampleOffsets();
  const rows = [];
  for (let j = 0; j < HIGH; j++) {
    let row = "";
    for (let i = 0; i < WIDE; i++) {
      const c = shade(layers, offsets, lens, cam, backdrop, i, j);
      row = row + hex2(c.r) + hex2(c.g) + hex2(c.b);
    }
    rows.push(row);
  }
  return rows;
}

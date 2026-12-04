export const WIDE = 64;
export const HIGH = 48;

function focalOf(lens) {
  return Math.max(1, lens.focal);
}

function focusOf(lens) {
  return Math.max(focalOf(lens) * 1.5, lens.focus * 1000);
}

function cellsPerMmOf(lens) {
  return WIDE / Math.max(1, lens.sensor);
}

function camera(lens, eye) {
  const f = focalOf(lens);
  const s = focusOf(lens);
  const image = (f * s) / (s - f);
  return { eye: eye, scale: image * cellsPerMmOf(lens) };
}

// blur disc diameter in cells for a thing at depth d meters
function blurAt(lens, d) {
  const f = focalOf(lens);
  const s = focusOf(lens);
  return (((f / Math.max(0.7, lens.aperture)) * f) / (s - f)) * (Math.abs(d * 1000 - s) / (d * 1000)) * cellsPerMmOf(lens);
}

// depths whose blur is at most one cell; far is -1 when it reaches infinity
function limits(lens) {
  const f = focalOf(lens);
  const s = focusOf(lens);
  const k = (((f / Math.max(0.7, lens.aperture)) * f) / (s - f)) * cellsPerMmOf(lens);
  const near = s / (1 + 1 / k) / 1000;
  const far = k > 1 ? s / (1 - 1 / k) / 1000 : -1;
  return { near: near, far: far };
}

function project(cam, shape) {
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

// The depth of the floor, or of the backdrop, along the picture row v.
function groundDepth(cam, backdrop, v) {
  const ry = (v - HIGH / 2) / cam.scale;
  return ry > 0 ? Math.min(backdrop, cam.eye / ry) : backdrop;
}

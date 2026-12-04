import { NONE } from "./prims.js";
// The box of the drawn outline, curves sampled (control points alone would overstate it).
export function bounds(contours) {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const c of contours) {
    for (let i = 0; i < c.length; i++) {
      const p = c[i];
      if (p.type === "OFFCURVE") continue;
      x0 = Math.min(x0, p.x); x1 = Math.max(x1, p.x); y0 = Math.min(y0, p.y); y1 = Math.max(y1, p.y);
      if (p.type !== "CURVE") continue;
      const a = c[(i - 3 + c.length) % c.length] ?? NONE, b = c[(i - 2 + c.length) % c.length] ?? NONE, d = c[(i - 1 + c.length) % c.length] ?? NONE;
      for (let k = 1; k < 8; k++) {
        const u = k / 8, v = 1 - u;
        const sx = v ** 3 * a.x + 3 * v * v * u * b.x + 3 * v * u * u * d.x + u ** 3 * p.x;
        const sy = v ** 3 * a.y + 3 * v * v * u * b.y + 3 * v * u * u * d.y + u ** 3 * p.y;
        x0 = Math.min(x0, sx); x1 = Math.max(x1, sx); y0 = Math.min(y0, sy); y1 = Math.max(y1, sy);
      }
    }
  }
  return x0 === Infinity ? { x0: 0, y0: 0, x1: 0, y1: 0 } : { x0: x0, y0: y0, x1: x1, y1: y1 };
}

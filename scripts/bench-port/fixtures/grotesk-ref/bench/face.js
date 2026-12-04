// @ts-nocheck: Bench, read by the kit from this text
// The reference's face. Never given to a leg.

const handle = (roundness) => 0.9 - 0.35 * Math.min(Math.max(roundness, 0), 1);

export function faceOf(v) {
  const s = v.stem;
  const t = Math.max(s * (1 - v.contrast), 6);
  return {
    x: v.xHeight, C: v.capHeight, A: v.ascender, D: v.descender,
    s, t, wd: s * (1 - 0.35 * v.contrast),
    o: v.overshoot, w: v.width, h: handle(v.roundness),
    serif: v.serif, sb: v.bearing, track: v.tracking,
    a2: v.aStorey >= 1.5, g2: v.gStorey >= 1.5,
    tan: Math.tan((v.slant * Math.PI) / 180),
  };
}

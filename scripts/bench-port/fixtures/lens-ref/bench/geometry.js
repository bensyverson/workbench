// @ts-nocheck: Bench, read by the kit from this text
// The reference's glass indices and sag. Never given to a leg.

const SPLIT = 0.69;

export const indices = (nd, vd) => {
  const delta = (nd - 1) / vd;
  return [nd + SPLIT * delta, nd, nd - (1 - SPLIT) * delta];
};

export function sag(r, y) {
  if (r === 0) return 0;
  return r - Math.sign(r) * Math.sqrt(Math.max(0, r * r - y * y));
}

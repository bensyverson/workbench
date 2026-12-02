// The face: every face-level number, read once from the params and handed to every glyph recipe as F.
// A recipe reads F and nothing else, so one param moves every glyph that uses it.
export const PARAM_NAMES = [
  "xHeight", "capHeight", "ascender", "descender", "stem", "contrast", "roundness", "width", "slant",
  "overshoot", "serif", "bearing", "tracking", "aStorey", "gStorey",
];

/** The widest range each param may declare; a Program may narrow it (the handles and sliders follow its own range). */
export const PARAM_LIMITS = {
  xHeight: [300, 700], capHeight: [450, 900], ascender: [450, 950], descender: [-400, -50],
  stem: [24, 200], contrast: [0, 0.7], roundness: [0, 1], width: [0.6, 1.7], slant: [0, 20],
  overshoot: [0, 40], serif: [0, 1], bearing: [10, 160], tracking: [-60, 120], aStorey: [1, 2], gStorey: [1, 2],
};

/** The handle ratio of a quarter curve: 0.5523 draws a circle, more is squarer. Roundness 1 is a circle, 0 a squircle. */
const handle = (roundness) => 0.9 - 0.35 * Math.min(Math.max(roundness, 0), 1);

/** Param values by name: from a run's params, or from the record's declarations (before a run exists). */
export function paramValues(record, live) {
  const out = {};
  for (const n of PARAM_NAMES) out[n] = live ? live[n] : record.params[n].value;
  return out;
}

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

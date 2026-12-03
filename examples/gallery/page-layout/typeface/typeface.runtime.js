import { defineRuntime } from "kit/define";
import { typeface } from "./typeface.grammar.js";

const SPACE = 32;
const LAST = 126;
const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
const plain = () => ({ widen: 1, tracking: 0, leading: 1, wordspace: 1, nudges: [] });
const startOf = (record) => record.start ?? Object.keys(record.face)[0];
const nudgeOf = (s, code) => s.nudges.find((n) => n.face === s.face && n.code === code);

function metricsOf(face, s) {
  const widths = new Map();
  for (const run of face.widths) for (const ch of run.chars) widths.set(ch.charCodeAt(0), run.width);
  const adjusted = (w) => Math.max(0, w * s.widen + s.tracking);
  const advance = [];
  for (let code = SPACE; code <= LAST; code++) {
    let w = (widths.get(code) ?? face.fallback) + (nudgeOf(s, code)?.delta ?? 0);
    if (code === SPACE) w *= s.wordspace;
    advance.push(adjusted(w));
  }
  return {
    advance,
    line: face.line * s.leading,
    ascent: face.ascent + (face.line * (s.leading - 1)) / 2,
    fallback: adjusted(face.fallback),
    family: face.family,
  };
}

function finish(record, s) {
  return {
    ...s,
    faces: Object.keys(record.face),
    nudge: nudgeOf(s, s.selected)?.delta ?? 0,
    metrics: metricsOf(record.face[s.face], s),
  };
}

export const typefaceRuntime = defineRuntime(typeface, {
  clock: () => ({ frame: true }),
  init: (record) => finish(record, {
    ...plain(), start: startOf(record), face: startOf(record), faces: [], selected: "e".charCodeAt(0), nudge: 0,
    metrics: { advance: [], line: 0, ascent: 0, fallback: 0, family: "" },
  }),
  step(state, { record, inputs }) {
    let s = { ...state };
    const start = startOf(record);
    if (start !== s.start || !record.face[s.face]) s = { ...s, start, face: start };
    for (const r of inputs.choose) if (Object.hasOwn(record.face, r.face)) s.face = r.face;
    for (const r of inputs.widen) s.widen = clamp(r.value, 0.5, 1.8);
    for (const r of inputs.tracking) s.tracking = clamp(r.value, -60, 200);
    for (const r of inputs.leading) s.leading = clamp(r.value, 0.8, 2.2);
    for (const r of inputs.wordspace) s.wordspace = clamp(r.value, 0.4, 3);
    for (const r of inputs.glyph) if (r.code >= SPACE && r.code <= LAST) s.selected = Math.round(r.code);
    for (const r of inputs.nudge) {
      const delta = clamp(r.value, -300, 600);
      const others = s.nudges.filter((n) => !(n.face === s.face && n.code === s.selected));
      s.nudges = delta === 0 ? others : [...others, { face: s.face, code: s.selected, delta }];
    }
    for (const r of inputs.reset) {
      s = r.all ? { ...s, ...plain() } : { ...s, nudges: s.nudges.filter((n) => !(n.face === s.face && n.code === s.selected)) };
    }
    return finish(record, s);
  },
  events: { in: { choose: 8, widen: 64, tracking: 64, leading: 64, wordspace: 64, glyph: 8, nudge: 64, reset: 4 }, out: {} },
});

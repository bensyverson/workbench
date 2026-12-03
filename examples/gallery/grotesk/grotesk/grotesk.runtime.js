import { defineRuntime } from "kit/define";
import { face } from "./grotesk.grammar.js";
import { paramValues, faceOf } from "./face.js";
import { buildFace } from "./build.js";
import { kernMap, setLine, setSpecimen, dialsFor, metricsOf } from "./layout.js";
import { WORD_W, DEFAULT_TEXT } from "./consts.js";

const r1 = (v) => Math.round(v * 10) / 10;

// The whole state is recomputed from the Program, the params and the text, so nothing is kept between steps.
function build(record, vals, text) {
  const F = faceOf(vals);
  const all = buildFace(F, record.glyph);
  const kern = kernMap(record);
  const line = setLine(text, all, kern, F.track);
  const fit = Math.min(1, WORD_W / Math.max(line.width, 1));
  const spec = setSpecimen(all, kern, F.track);
  const missing = Array.from(new Set(Array.from(text).filter((ch) => !all.some((g) => g.ch === ch)))).join("");
  return {
    name: record.name,
    text,
    fit,
    width: line.width,
    specFit: spec.fit,
    face: {
      xHeight: vals.xHeight, capHeight: vals.capHeight, ascender: vals.ascender, descender: vals.descender,
      stem: vals.stem, contrast: vals.contrast, unitsPerEm: 1000,
    },
    glyphs: all.map((g) => ({
      ch: g.ch, name: g.name, custom: g.custom, adv: r1(g.adv), lsb: r1(g.lsb), rsb: r1(g.rsb), x1: r1(g.x1), y0: r1(g.y0), y1: r1(g.y1),
      contours: g.contours, nodes: g.nodes, d: g.d,
    })),
    line: line.items,
    spec: spec.spec,
    kerns: record.kern.map((k) => ({ pair: k.pair, value: k.value })),
    dials: dialsFor(F, all, line, fit),
    missing,
    metrics: metricsOf(F, all, vals),
  };
}

export const groteskRuntime = defineRuntime(face, {
  clock: (record) => ({ demand: true }),
  init: (record) => build(record, paramValues(record, null), DEFAULT_TEXT),
  step(state, { record, inputs, params }) {
    const records = inputs.text;
    const text = records.length > 0 ? records[records.length - 1].value : state.text;
    return build(record, paramValues(record, params), text);
  },
  events: { in: { text: 8 }, out: {} },
});

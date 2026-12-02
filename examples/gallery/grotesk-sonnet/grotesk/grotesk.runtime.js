import { defineRuntime } from "kit/define";
import { face } from "./grotesk.grammar.js";
import { buildAll, glyphD, metricsOf, kOf } from "./geometry.js";

const FIRST_WORD = "Hold";

function derive(record, word) {
  const { face: f, glyphs } = buildAll(record);
  const byName = {};
  for (const g of glyphs) byName[g.name] = g;
  const t = f.stem * (1 - f.contrast);
  let pen = 0;
  const set = [];
  let stemG = [-60, -100], roundG = [-60, -200], contrastG = [-60, -300];
  let haveStem = false, haveRound = false, haveContrast = false;
  for (const ch of Array.from(word)) {
    const g = byName[ch];
    if (!g) { pen += 300; continue; }
    const src = record.glyph.find((r) => r.name === ch);
    for (const c of src.calls) {
      const a = c.args;
      if (!haveStem && c.slot === "stem") { stemG = [pen + a[0] + f.stem, -(a[1] + a[2]) / 2]; haveStem = true; }
      if (!haveRound && (c.slot === "bowl" || c.slot === "arch")) {
        // a point on the shoulder's outer curve, so the handle moves with the roundness
        const p = g.paths[0];
        const s = c.slot === "bowl" ? p.segs[0] : p.segs[1];
        const p0 = c.slot === "bowl" ? p.start : p.segs[0].to;
        roundG = [pen + (p0[0] + 3 * s.c1[0] + 3 * s.c2[0] + s.to[0]) / 8, -(p0[1] + 3 * s.c1[1] + 3 * s.c2[1] + s.to[1]) / 8];
        haveRound = true;
      }
      if (!haveContrast && (c.slot === "bowl" || c.slot === "arch")) {
        // the inner edge of the top stroke: dragging it up thins the stroke, which is more contrast
        contrastG = [pen + (a[0] + a[1]) / 2, -(a[c.slot === "bowl" ? 3 : 2] - t)];
        haveContrast = true;
      }
    }
    set.push({ ch, x: pen, d: glyphD(g, pen) });
    pen += g.advance;
  }
  return {
    word, stem: f.stem, roundness: f.roundness, contrast: f.contrast, xHeight: f.xHeight, capHeight: f.capHeight, ascender: f.ascender, descender: f.descender,
    width: pen,
    stemGx: stemG[0], stemGy: stemG[1], roundGx: roundG[0], roundGy: roundG[1], contrastGx: contrastG[0], contrastGy: contrastG[1],
    set,
    table: glyphs.map(metricsOf),
  };
}

export const groteskRuntime = defineRuntime(face, {
  clock: (record) => ({ frame: true }),
  init: (record, ctx) => derive(record, FIRST_WORD),
  step(state, { record, inputs }) {
    let word = state.word;
    for (const r of inputs.word) word = r.value;
    return derive(record, word);
  },
  events: { in: { word: 8 }, out: {} },
});

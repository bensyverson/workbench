import { defineDialect, list, struct } from "kit/define";

import { WORD_W, SPEC_W } from "./consts.js";

// Frames: the word view draws the typed text large with its guides and handles; the specimen draws fixed lines.
export const grotesk = defineDialect({
  name: "grotesk",
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  params: { object: "Params", name: "$" },
  environment(program) {
    const members = {};
    for (const n of Object.keys(program.params ?? {})) members[n] = "f64";
    return { objects: { Params: { members } } };
  },
  frames: {
    em: { dims: 1, note: "font design units: thousandths of the type size" },
    word: {
      dims: 2,
      note: "font units across the typed text, y down (the font's y negated), baseline at 0; the text is scaled to fit and every point here is already scaled",
      extent: (record) => ({ min: [-300, -1000], max: [WORD_W + 300, 450] }),
    },
    specimen: {
      dims: 2,
      note: "the specimen lines, y down, one line every 1150 units",
      extent: (record) => ({ min: [0, 0], max: [SPEC_W + 400, 7900] }),
    },
  },
  ports: {
    out: {
      metrics: {
        seam: "{ advance: list<f64@em, 95>, line: f64@em, ascent: f64@em, fallback: f64@em, family: str }",
        from: "metrics",
        note: "the face's metrics table, without kerning: advance[i] is the width of character code 32 + i, tracking included; fallback is the .notdef width; line is baseline to baseline; ascent is line top to baseline; family is a stand-in CSS font-family (the outlines are not sent)",
      },
    },
    in: {
      text: { seam: "Event<{ value: str }>", note: "the text typed into the Text control; the face is set in it", delivery: { keepLast: 1 } },
    },
  },
  state: {
    name: "str",
    text: "str",
    fit: "f64",
    width: "f64",
    specFit: "f64",
    face: struct({
      xHeight: "f64", capHeight: "f64", ascender: "f64", descender: "f64", stem: "f64", contrast: "f64", unitsPerEm: "f64",
    }),
    glyphs: list(struct({
      ch: "str", name: "str", custom: "bool", adv: "f64", lsb: "f64", rsb: "f64", x1: "f64", y0: "f64", y1: "f64",
      contours: "f64", nodes: "f64", d: "str",
    }), 200),
    line: list(struct({ g: "f64", x: "f64", missing: "bool" }), 64),
    spec: list(struct({ g: "f64", x: "f64", y: "f64", missing: "bool" }), 160),
    kerns: list(struct({ pair: "str", value: "f64" }), 120),
    dials: list(struct({ label: "str", to: "str", x: "f64", y: "f64", ax: "f64", ay: "f64" }), 16),
    missing: "str",
    metrics: struct({ advance: list("f64", 95), line: "f64", ascent: "f64", fallback: "f64", family: "str" }),
  },
  text(state) {
    const miss = state.missing === "" ? "" : `, no glyph for ${state.missing}`;
    return `grotesk ${state.name}: set "${state.text}" in ${state.glyphs.length} glyphs, x-height ${state.face.xHeight}, cap ${state.face.capHeight}, stem ${state.face.stem}${miss}`;
  },
});

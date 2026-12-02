import { defineDialect, list, struct, enumOf } from "kit/define";

export const grotesk = defineDialect({
  name: "grotesk",
  frames: {
    em: {
      dims: 2,
      note: "font units, drawn with y pointing down (the glyph's y is negated); origin at the baseline's left end",
      extent: (record) => ({ min: [-100, -900], max: [2400, 300] }),
    },
  },
  ports: {
    in: {
      word: {
        seam: "Event<{ value: str }>",
        note: "the word the person types into the Word control; each record replaces the set word",
      },
    },
  },
  state: {
    word: "str",
    stemWidth: "f64",
    xHeight: "f64",
    capHeight: "f64",
    guideX: "f64",
    railX: "f64",
    line: list(struct({ glyph: "f64", dx: "f64" }), 40),
    glyphs: list(
      struct({
        name: "str",
        unicode: "f64",
        advance: "f64",
        count: "f64",
        contours: "f64",
        nodes: list(
          struct({
            x: "f64",
            y: "f64",
            kind: enumOf(["LINE", "CURVE", "OFFCURVE"]),
            contour: "f64",
          }),
          240
        ),
      }),
      16
    ),
  },
  text(state) {
    return `word ${JSON.stringify(state.word)}, ${state.glyphs.length} glyphs, stem set by the Program`;
  },
});

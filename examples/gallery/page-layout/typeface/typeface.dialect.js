import { defineDialect, list, struct } from "kit/define";

const advance = list("f64", 95);

export const typefaceDialect = defineDialect({
  name: "typeface",
  numberType: "f64",
  frames: {
    em: { dims: 1, note: "thousandths of the type size (font design units)" },
  },
  ports: {
    out: {
      metrics: {
        seam: "{ advance: list<f64@em, 95>, line: f64@em, ascent: f64@em, fallback: f64@em, family: str }",
        from: "metrics",
        note: "the metrics table: advance[i] is the width of character code 32 + i (printable ASCII); fallback is the width of any other character; line is baseline to baseline; ascent is top of line to baseline; family is a CSS font-family for drawing",
      },
    },
    in: {
      choose: { seam: "Event<{ face: str }>", note: "switch to the declared face of this name" },
      widen: { seam: "Event<{ value: f64 }>", note: "horizontal scale of every advance, 1 is as designed" },
      tracking: { seam: "Event<{ value: f64 }>", note: "added to every advance, thousandths of an em" },
      leading: { seam: "Event<{ value: f64 }>", note: "multiplies the face's line height" },
      wordspace: { seam: "Event<{ value: f64 }>", note: "multiplies the width of the space" },
      glyph: { seam: "Event<{ code: f64 }>", note: "select the character with this code" },
      nudge: { seam: "Event<{ value: f64 }>", note: "extra width of the selected character in the current face, thousandths of an em" },
      reset: { seam: "Event<{ all: bool = true }>", note: "true puts every adjustment back; false only the selected character" },
    },
  },
  state: {
    start: "str",
    face: "str",
    faces: list("str"),
    widen: "f64",
    tracking: "f64",
    leading: "f64",
    wordspace: "f64",
    selected: "f64",
    nudge: "f64",
    nudges: list(struct({ face: "str", code: "f64", delta: "f64" })),
    metrics: struct({ advance, line: "f64", ascent: "f64", fallback: "f64", family: "str" }),
  },
  text(s) {
    return `face ${s.face} (of ${s.faces.join(", ")}) widen ${s.widen} tracking ${s.tracking} leading ${s.leading} wordspace ${s.wordspace}\n` +
      `line ${Math.round(s.metrics.line)} space ${Math.round(s.metrics.advance[0] ?? 0)} selected '${String.fromCharCode(s.selected)}' nudge ${s.nudge}; ${s.nudges.length} nudged`;
  },
});

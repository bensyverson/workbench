import { defineDialect, exact, struct } from "kit/define";

// A typeface: its Program names a family and the cuts it has; while it runs it computes the face's measurements.
export const faceDialect = defineDialect({
  name: "face",
  numberType: "f64",
  text: (s) => `unitsPerEm ${s.measures.unitsPerEm} ascent ${s.measures.ascent} xHeight ${s.measures.xHeight}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { measures: struct({ unitsPerEm: "f64", ascent: "f64", descent: "f64", xHeight: "f64" }) },
  ports: {
    out: {
      measures: { seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }", from: "measures", note: "the face's measurements, as it computes them" },
      weights: { seam: "str", declared: (record) => record.cut.map((c) => String(c.weight)).join(" "), note: "the weights the face has, as numbers separated by spaces, known when built" },
    },
  },
});

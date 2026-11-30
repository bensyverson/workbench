import { defineDialect, exact, struct } from "kit/define";

// A typeface: its Program names a family and the cuts it has; while it runs it computes the face's measurements.
export const faceDialect = defineDialect({
  name: "face",
  numberType: "f64",
  text: (s) => `unitsPerEm ${s.measures.unitsPerEm} ascent ${s.measures.ascent} xHeight ${s.measures.xHeight}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { measures: struct({ unitsPerEm: "f64", ascent: "f64", descent: "f64", xHeight: "f64" }) },
  ports: {
    out: { weights: { seam: "list<f64, 64>", declared: (record) => [...new Set((record.cut ?? []).map((c) => c.weight))], note: "the weights its cuts have, known when built" },
      measures: { seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }", from: "measures", note: "the face's measurements, as it computes them" } },
  },
});

import { defineDialect, list, struct } from "kit/define";

// A printed sheet: boxes in boxes, text set in typefaces. All lengths in millimeters.
export const sheetDialect = defineDialect({
  name: "sheet",
  state: {
    lines: list(struct({ face: "str", size: "f64", weight: "f64", x: "f64", y: "f64", text: "str" })),
    height: "f64",
  },
  ports: {
    in: {
      metrics: { each: "face", seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }", required: true,
        note: "one face's measurements; wire each face's measures output here" },
    },
  },
  text: (s) => [`sheet ${s.height.toFixed(1)} mm tall`,
    ...s.lines.map((l) => `${l.x.toFixed(1)},${l.y.toFixed(1)} ${l.face} ${l.size}pt ${l.weight}: ${l.text}`)].join("\n"),
});

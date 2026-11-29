import { defineDialect, struct, list } from "kit/define";

export const sheetDialect = defineDialect({
  name: "sheet",
  ports: {
    in: {
      // One input for each face the sheet names: page.in.measures.<face>
      measures: {
        each: "face",
        seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }",
        required: true,
        note: "that face's measurements, in its own units; its text is broken into lines by them",
      },
    },
  },
  state: {
    // The set page: x, y (the baseline) and size are what a printer needs. x, y in mm from the top left.
    lines: list(struct({ text: "str", face: "str", weight: "f64", size: "f64", x: "f64", y: "f64" })),
    overflows: "bool",
  },
  text(state) {
    const rows = state.lines.map((l) =>
      `${l.x.toFixed(1)},${l.y.toFixed(1)} mm  ${l.face} ${l.weight} ${l.size}pt  ${l.text}`);
    if (state.overflows) rows.push("The text runs past the foot of the paper.");
    return rows.join("\n");
  },
});

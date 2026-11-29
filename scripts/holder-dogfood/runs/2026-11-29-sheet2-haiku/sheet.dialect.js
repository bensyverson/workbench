import { defineDialect, list, struct } from "kit/define";

// What a sheet means: the lines it has broken, and the measurements a face sends it.
export const sheetDialect = defineDialect({
  name: "sheet",
  ports: {
    in: {
      measures: {
        each: "faces",   // one member per face the sheet holds (the `program("faces")` namespace)
        seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }",   // GUESS: the face's own seam is not on my pages
        required: true,
        note: "the measurements of one face, from its own Program: used to break and space its lines",
      },
    },
  },
  state: {
    lines: list(struct({ face: "str", size: "f64", leading: "f64", text: "str" }), 500),   // 500: my choice
  },
  text(state) {
    return state.lines
      .map((l) => `${l.face} ${l.size}pt, leading ${l.leading}mm: ${l.text}`)
      .join("\n");
  },
});

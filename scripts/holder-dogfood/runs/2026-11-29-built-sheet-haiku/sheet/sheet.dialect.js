import { defineDialect, list, struct } from "kit/define";

// A printed sheet: a page of boxes, the text in them set in faces the sheet holds. While it runs it breaks each text into lines
// with each face's own measurements, which reach it as one value input per face.
export const sheetDialect = defineDialect({
  name: "sheet",
  state: { texts: list(struct({ lines: list("str", 200) })) },
  ports: {
    in: {
      measures: {
        each: "face",
        seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }",
        required: true,
        note: "the measurements of one face the sheet holds, as the face computes them; one input for each face",
      },
    },
  },
  text: (s) => s.texts.map((t, i) => `text ${i + 1}\n${t.lines.join("\n")}`).join("\n\n"),
});

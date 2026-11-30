import { defineDialect, exact, list, struct } from "kit/define";

const MEASURES = "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }";

// Sets pages of text in typefaces written in another language: it holds them and runs none of them.
export const layoutDialect = defineDialect({
  name: "layout",
  numberType: "f64",
  text: (s) => `pages ${s.pages}`,
  targets: { js: { accepts: "*", compare: exact() } },
  // each line as set: its words, its baseline and its size, in millimeters
  state: { pages: "f64", width: "f64", height: "f64", lines: list(struct({ words: "str", y: "f64", size: "f64" }), 64) },
  inputs: { object: "In", name: "inp" },
  objects: { In: { label: "the inputs (inp)", members: {} } },
  globals: { inp: "In" },
  frames: { sheet: { dims: 2, note: "millimeters on one page, from its top left corner", extent: (record) => ({ min: [0, 0], max: [record.page.width, record.page.height] }) } },
  ports: { in: { metrics: { each: "face", seam: MEASURES, required: true, note: "the measurements of that face, which the lines are set by" } } },
});

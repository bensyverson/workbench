import { workbench } from "kit/workbench";
import { face } from "grotesk";
import { setter } from "setter";

// Shape the letters of a face; the page beside it is set with their widths and breaks its lines again.
export default ($) => {
  const design = face("design")
    .param("xHeight", { value: 500, min: 300, max: 700 })
    .param("capHeight", { value: 700, min: 450, max: 900 })
    .param("ascender", { value: 750, min: 450, max: 950 })
    .param("descender", { value: -200, min: -400, max: -50 })
    .param("stem", { value: 84, min: 24, max: 200 })
    .param("contrast", { value: 0.12, min: 0, max: 0.7 })
    .param("roundness", { value: 0.7, min: 0, max: 1 })
    .param("width", { value: 1, min: 0.6, max: 1.7 })
    .param("slant", { value: 0, min: 0, max: 20 })
    .param("overshoot", { value: 12, min: 0, max: 40 })
    .param("serif", { value: 0, min: 0, max: 1 })
    .param("bearing", { value: 50, min: 10, max: 160 })
    .param("tracking", { value: 0, min: -60, max: 120 })
    .param("aStorey", { value: 2, min: 1, max: 2 })
    .param("gStorey", { value: 1, min: 1, max: 2 })
    .kern([
      { pair: "AV", value: -70 }, { pair: "AW", value: -50 }, { pair: "AY", value: -70 }, { pair: "AT", value: -70 },
      { pair: "VA", value: -70 }, { pair: "WA", value: -50 }, { pair: "YA", value: -70 }, { pair: "TA", value: -70 },
      { pair: "LT", value: -80 }, { pair: "LV", value: -80 }, { pair: "LY", value: -80 }, { pair: "To", value: -80 },
      { pair: "Ta", value: -80 }, { pair: "Te", value: -80 }, { pair: "Tr", value: -50 }, { pair: "Tu", value: -50 },
      { pair: "Ty", value: -60 }, { pair: "Va", value: -40 }, { pair: "Ve", value: -40 }, { pair: "Vo", value: -40 },
      { pair: "Yo", value: -60 }, { pair: "Ye", value: -60 }, { pair: "Wa", value: -30 }, { pair: "P.", value: -80 },
      { pair: "r,", value: -60 }, { pair: "r.", value: -60 },
    ])
    .glyph("pipe")
      .metrics({ code: 124 })
      .stem({ x: 0, from: "descender", to: "ascender" })
    .glyph("underscore")
      .metrics({ code: 95 })
      .bar({ x0: 0, x1: 500, at: "descender" });

  const sheet = setter("sheet")
    .param("measure", { value: 260, min: 80, max: 420 })
    .param("height", { value: 320, min: 80, max: 500 })
    .param("size", { value: 12, min: 6, max: 36 })
    .param("margin", { value: 24, min: 0, max: 60 })
    .param("indent", { value: 14, min: 0, max: 48 })
    .param("gap", { value: 0.4, min: 0, max: 2 })
    .param("align", { value: "justify", options: ["left", "justify", "center", "right"] })
    .param("breaks", { value: "balanced", options: ["firstfit", "balanced"] })
    .param("keep", { value: true })
    .text("A typeface is a set of widths before it is anything else. Make the letters wider and every line holds fewer words, so the paragraph grows longer and may spill on to another page.\nRaise the x-height, thicken the stems or loosen the spacing, and watch where the lines break.");

  return workbench("grotesk-page")
    .part(design).part(sheet)
    .edge(design.frame.em, sheet.frame.fu, { scale: 1 })
    .wire(design.out.metrics, sheet.in.metrics)
    // The word view is wide and its handles crowd one another in a narrow cell, so it takes the full width.
    .show({ dir: "column", items: [
      { share: 3, cell: design.view.word },
      { share: 6, cell: { dir: "row", items: [
        { share: 1, cell: { tabs: [design.view.panel, design.view.specimen, sheet.view.draft] } },
        { share: 1, cell: { tabs: [sheet.view.proof, sheet.view.desk] } },
      ] } },
      { share: 1, cell: "controls" },
    ] });
};

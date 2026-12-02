import { defineUI } from "kit/define";
import { typeface } from "./grotesk.grammar.js";

export const typefaceUI = defineUI(typeface, {
  views: {
    glyphs: { render: "./view.js", label: "Glyphs", frame: "em" },
  },
  controls: {
    word: { kind: "text", label: "Word", value: "Hon", max: 40 },
  },
  grips: {
    stemWidth: {
      kind: "length",
      label: "stem width",
      at: (s, $) => [s.guideX + s.stemWidth, -s.capHeight / 2],
      center: (s, $) => [s.guideX, -s.capHeight / 2],
      axis: (s, $) => [1, 0],
      to: (s, $) => "arg.Grotesk.proportions:0.stemWidth",
    },
    xHeight: {
      kind: "length",
      label: "x-height",
      axis: (s, $) => [0, 1],
      center: (s, $) => [s.railX, 0],
      at: (s, $) => [s.railX, -s.xHeight],
      to: (s, $) => "arg.Grotesk.proportions:0.xHeight",
    },
  },
  actions: {
    saveGlyphs: { label: "Save .glyphs", module: "./save.js", export: "saveGlyphs", gives: "file" },
  },
  tiles: {
    metrics: {
      title: "Metrics",
      body: [
        {
          kind: "table",
          label: "Glyphs",
          rows: "glyphs",
          columns: [
            "name",
            { label: "Advance", value: (row) => row.advance },
            { label: "Nodes", value: (row) => row.count },
            { label: "Contours", value: (row) => row.contours },
          ],
        },
      ],
    },
  },
});

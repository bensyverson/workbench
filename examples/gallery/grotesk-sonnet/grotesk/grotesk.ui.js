import { defineUI } from "kit/define";
import { face } from "./grotesk.grammar.js";

export const groteskUI = defineUI(face, {
  views: {
    page: { render: "./view.js", label: "Word", frame: "page", fit: "width" },
  },
  controls: {
    word: { kind: "text", label: "Word", value: "Hold", max: 6 },
  },
  grips: {
    stemGrip: { kind: "length", label: "stem width", at: (s, $) => [s.stemGx, s.stemGy], axis: (s, $) => [1, 0], center: (s, $) => [s.stemGx - s.stem, s.stemGy], to: (s, $) => "arg.sans.stemWidth:0" },
    roundGrip: { kind: "scale", label: "roundness", at: (s, $) => [s.roundGx, s.roundGy], axis: (s, $) => [1, 0], center: (s, $) => [s.roundGx - s.roundness * 1000, s.roundGy], to: (s, $) => "arg.sans.roundness:0" },
    contrastGrip: { kind: "scale", label: "contrast", at: (s, $) => [s.contrastGx, s.contrastGy], axis: (s, $) => [0, -1], center: (s, $) => [s.contrastGx, s.contrastGy + s.contrast * s.stem], to: (s, $) => "arg.sans.contrast:0" },
  },
  actions: {
    saveGlyphs: { label: "Save .glyphs", module: "./glyphs.js", export: "glyphsFile", gives: "file" },
  },
  tiles: {
    metrics: { title: "Glyph metrics", body: [
      { kind: "table", label: "per glyph", rows: "table", columns: ["name", "advance", "paths", "nodes", "curves", "lines", "left", "right"] },
    ] },
  },
});

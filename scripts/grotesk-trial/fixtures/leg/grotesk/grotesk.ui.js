// @ts-nocheck
import { defineUI, split } from "kit/define";
import { grotesk } from "./grotesk.grammar.js";

// The specimen is a framed SVG: every glyph in a row, a handle on the first stem (its width) and one on a rail under
// the row (roundness). The word view sets what the person typed. The metrics are a table tile. The action writes a
// .glyphs file.
export const groteskUI = defineUI(grotesk, {
  views: {
    specimen: { render: "./grotesk-specimen.js", label: "Specimen", frame: "em" },
    word: { render: "./grotesk-word.js", label: "Word" },
  },
  layout: split("column", [3, 2], "specimen", "word"),
  controls: { word: { kind: "text", label: "Word", max: 24, value: "hand", to: "arg.sans.word:0" } },
  grips: {
    stem: { kind: "length", at: (s) => [100 + 70 + s.stem, 800 - s.xHeight / 2], axis: () => [1, 0], to: (s) => s.stemAt, label: "stem width" },
    roundness: { kind: "length", at: (s) => [200 + 400 * s.roundness, 940], axis: () => [400, 0], to: (s) => s.roundnessAt, label: "roundness" },
  },
  actions: { glyphs: { label: "Export .glyphs", module: "./grotesk-export.js", export: "exportGlyphs", gives: "file" } },
  tiles: {
    metrics: { title: "Metrics", body: [
      { kind: "table", label: "Glyph metrics", rows: "glyphs", columns: ["name", "advance", "nodes", "contours"] },
    ] },
  },
});

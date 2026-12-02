import { defineUI, split } from "kit/define";
import { face } from "./grotesk.grammar.js";

export const groteskUI = defineUI(face, {
  views: {
    word: { render: "./word.view.js", label: "Text", frame: "word" },
    specimen: { render: "./specimen.view.js", label: "Specimen", frame: "specimen" },
    panel: { panel: "./panel.js", label: "Face" },
  },
  controls: {
    text: { kind: "text", label: "Text", value: "Hamburgefonstiv", max: 48, note: "any text; a character the face lacks is drawn as a red .notdef box" },
  },
  grips: {
    // One handle per face-level number: the runtime places each beside what it drives and says which param it writes.
    dial: {
      each: "dials",
      kind: "length",
      frame: "word",
      at: (d, s, $) => [d.x, d.y],
      axis: (d, s, $) => [d.ax, d.ay],
      to: (d, s, $) => d.to,
    },
  },
  actions: {
    glyphs: { label: "Export .glyphs", module: "./glyphs.js", export: "glyphsFile", gives: "file" },
    specimen: { label: "Export specimen .svg", module: "./glyphs.js", export: "specimenSvg", gives: "file" },
  },
  tiles: {
    metrics: {
      title: "Metrics",
      body: [
        { kind: "stat", label: "glyphs", value: (s) => s.glyphs.length },
        { kind: "table", label: "per glyph", rows: "glyphs", columns: [
          "name",
          { label: "advance", value: (g) => g.adv },
          { label: "lsb", value: (g) => g.lsb },
          { label: "rsb", value: (g) => g.rsb },
          { label: "top", value: (g) => g.y1 },
          { label: "contours", value: (g) => g.contours },
          { label: "nodes", value: (g) => g.nodes },
        ] },
      ],
    },
  },
  layout: split("row", [5, 3],
    split("column", [3, 2], "word", "specimen"),
    split("column", [3, 1], "panel", "controls")),
});

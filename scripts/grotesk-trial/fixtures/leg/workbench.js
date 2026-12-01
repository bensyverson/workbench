// @ts-nocheck
import { workbench, page } from "kit/workbench";
import { grotesk } from "grotesk";

// A small grotesque: seven glyphs from stems, bowls and one arch, set by the face's proportions.
export default () => {
  const sans = grotesk("sans")
    .word("hand")
    .metrics({ xHeight: 520, capHeight: 720, stem: 84, contrast: 0.15, roundness: 0.6 })
    .glyph("l").stem({ x: 70, height: "cap" }).advance(240)
    .glyph("i").stem({ x: 70, height: "x" }).advance(240)
    .glyph("n").stem({ x: 70, height: "x" }).arch({ x: 70, width: 400 })
    .glyph("h").stem({ x: 70, height: "cap" }).arch({ x: 70, width: 400 })
    .glyph("o").bowl({ x: 70, width: 440, height: "x" })
    .glyph("b").stem({ x: 70, height: "cap" }).bowl({ x: 70, width: 440, height: "x" })
    .glyph("d").bowl({ x: 70, width: 440, height: "x" }).stem({ x: 510, edge: "right", height: "cap" });
  return workbench("grotesk-sans").part(sans)
    .wire(page.out.word, sans.in.word)
    .show({ dir: "column", items: [
      { share: 3, cell: sans.view.specimen },
      { share: 2, cell: { tabs: [sans.view.word, "controls"] } },
    ] });
};

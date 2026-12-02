import { workbench, page } from "kit/workbench";
import { typeface } from "grotesk";

export default ($) => {
  const font = typeface("Grotesk")
    .proportions({ stemWidth: 80, xHeight: 500, capHeight: 700, roundness: 1 })
    .glyph("H")
      .metrics({ advance: 560, unicode: 72 })
      .stem({ from: "left", inset: 60, reach: "capHeight" })
      .stem({ from: "right", inset: 60, reach: "capHeight" })
      .bar({ left: 60, right: 500, y: 330, thickness: 70 })
    .glyph("I")
      .metrics({ advance: 300, unicode: 73 })
      .stem({ from: "left", inset: 110, reach: "capHeight" })
    .glyph("l")
      .metrics({ advance: 300, unicode: 108 })
      .stem({ from: "left", inset: 110, reach: "capHeight" })
    .glyph("n")
      .metrics({ advance: 560, unicode: 110 })
      .arch({ left: 60, right: 500, reach: "xHeight" })
    .glyph("O")
      .metrics({ advance: 620, unicode: 79 })
      .ring({ left: 40, right: 580, reach: "capHeight", overshoot: 12 })
    .glyph("o")
      .metrics({ advance: 540, unicode: 111 })
      .ring({ left: 40, right: 500, reach: "xHeight", overshoot: 12 });

  return workbench("grotesk")
    .part(font)
    .wire(page.out.word, font.in.word)
    .show(font.view.glyphs);
};

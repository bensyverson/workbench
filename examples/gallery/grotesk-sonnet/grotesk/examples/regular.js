import { face } from "../grotesk.grammar.js";

export default ($) => face("Grotesk")
  .stemWidth(84).contrast(0.12).roundness(0.55)
  .xHeight(520).capHeight(720).ascender(750).descender(-200)
  .glyph("l").advance(270).stem(93, 0, 750)
  .glyph("o").advance(600).bowl(44, 556, -10, 530);

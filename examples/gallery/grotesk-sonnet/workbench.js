import { workbench, page } from "kit/workbench";
import { face } from "grotesk";

export default ($) => {
  const grotesk = face("sans")
    .stemWidth(84).contrast(0.12).roundness(0.55)
    .xHeight(520).capHeight(720).ascender(750).descender(-200)
    .glyph("l").advance(270).stem(93, 0, 750)
    .glyph("H").advance(700).stem(90, 0, 720).stem(526, 0, 720).barUp(90, 610, 325)
    .glyph("E").advance(600).stem(90, 0, 720).barUp(90, 540, 0).barUp(90, 500, 325).barDown(90, 540, 720)
    .glyph("T").advance(600).barDown(60, 540, 720).stem(258, 0, 720)
    .glyph("o").advance(600).bowl(44, 556, -10, 530)
    .glyph("n").advance(560).stem(88, 0, 520).arch(88, 472, 530, 330)
    .glyph("d").advance(620).bowl(44, 540, -10, 530).stem(456, 0, 750);
  return workbench("grotesk").part(grotesk).wire(page.out.word, grotesk.in.word).show(grotesk);
};

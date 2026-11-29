import { sheet } from "../lang.grammar.js";
import { face } from "face";

export default ($) => {
  const serif = face("Serif").family("Garamond").weight(400).sizes(8, 96);
  return sheet("OneFace")
    .face(serif)
    .page({
      size: { width: 210, height: 297 },
      margin: 10,
      down: [
        { size: { width: 190, height: 40 }, text: { face: serif, points: 36, words: "Headline" } },
        { size: { width: 190, height: 230 }, text: { face: serif, points: 11, words: "Body text." } },
      ],
    });
};

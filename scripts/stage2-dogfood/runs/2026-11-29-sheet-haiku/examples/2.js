import { sheet } from "../lang.grammar.js";
import { face } from "face";

export default ($) => {
  const head = face("Head").family("Garamond").weight(700).sizes(18, 72);
  const body = face("Body").family("Helvetica").weight(400).sizes(6, 14);
  return sheet("TwoFaces")
    .face(head)
    .face(body)
    .page({
      size: { width: 210, height: 297 },
      margin: 12,
      down: [
        { size: { width: 186, height: 30 }, text: { face: head, points: 40, words: "Headline" } },
        {
          size: { width: 186, height: 200 },
          across: [
            { size: { width: 90, height: 200 }, text: { face: body, points: 9, words: "Column one." } },
            { size: { width: 90, height: 200 }, text: { face: body, points: 9, words: "Column two." } },
          ],
        },
        { size: { width: 186, height: 20 }, view: head.view.specimen },
      ],
    });
};

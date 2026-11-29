import { sheet } from "../sheet.grammar.js";
import { face } from "face";

export default ($) => {
  const text = face("Text")
    .family("Source Serif")
    .cut({ weight: 400, slant: false })
    .cut({ weight: 700, slant: false });

  return sheet("Poster")
    .face(text)
    .paper({ width: 210 })
    .page({
      margin: 12,
      down: [
        { text: "Spring Fair", face: text, size: 48, weight: 700 },
        { text: "Stalls, music and bread from ten until dusk. Bring a bag.", face: text, size: 14, weight: 400 },
      ],
    });
};

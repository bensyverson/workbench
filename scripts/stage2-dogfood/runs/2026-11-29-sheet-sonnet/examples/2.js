import { sheet } from "../lang.grammar.js";
import { face } from "face";

export default ($) => {
  const display = face("display").family("Playfair Display").weight(700).sizes(18, 96);
  const body = face("body").family("Source Serif").weight(400).sizes(7, 18);
  return sheet("newsletter")
    .face(display)
    .face(body)
    .page({ width: 210, height: 297, down: [
      { width: 180, height: 267, margin: 15, down: [
        { width: 180, height: 35, face: display, points: 54, text: "The Allotment News" },
        { width: 180, height: 192, across: [
          { width: 86, height: 192, margin: 2, face: body, points: 10, text: "Seed orders are due at the end of the month. Bring your list to the shed on Saturday morning." },
          { width: 86, height: 192, margin: 2, face: body, points: 10, text: "The water will be turned off from the first frost. Drain your hoses and store them under cover." },
        ] },
        { width: 180, height: 40, show: display.view.specimen },
      ] },
    ] });
};

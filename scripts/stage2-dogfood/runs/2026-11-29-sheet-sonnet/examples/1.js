import { sheet } from "../lang.grammar.js";
import { face } from "face";

export default ($) => {
  const serif = face("serif").family("Source Serif").weight(400).sizes(8, 72);
  return sheet("notice")
    .face(serif)
    .page({ width: 210, height: 297, down: [
      { width: 180, height: 267, margin: 15, down: [
        { width: 180, height: 40, face: serif, points: 48, text: "Library closed Monday" },
        { width: 180, height: 227, face: serif, points: 12, text: "The reading room and the lending desk are closed on Monday for repairs. Returns may be left in the box by the door." },
      ] },
    ] });
};

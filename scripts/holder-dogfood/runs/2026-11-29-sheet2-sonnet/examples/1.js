import { face } from "face";
import { sheet } from "../lang.grammar.js";

export default ($) => {
  const serif = face("serif").family("Source Serif")
    .cut({ weight: 400, slant: false })
    .cut({ weight: 700, slant: false });

  return sheet("notice")
    .face(serif)
    .paper({ width: 210, height: 297 })
    .box({ margin: 15, down: [
      { text: "The library is closed on Monday", face: serif, size: 32, weight: 700, margin: 4 },
      { text: "We are moving the shelves on the ground floor. Return books through the slot beside the front door, and they will be checked in on Tuesday morning.", face: serif, size: 12, weight: 400, margin: 4 },
    ] });
};

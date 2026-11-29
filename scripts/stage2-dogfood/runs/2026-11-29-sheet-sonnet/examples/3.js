import { sheet } from "../lang.grammar.js";
import { face } from "face";

export default ($) => {
  const serif = face("serif").family("Source Serif").weight(400).sizes(7, 60);
  const sans = face("sans").family("Source Sans").weight(600).sizes(8, 72);
  return sheet("specimenSheet")
    .face(serif)
    .face(sans)
    .page({ width: 297, height: 210, down: [
      { width: 277, height: 190, margin: 10, down: [
        { width: 277, height: 30, face: sans, points: 42, text: "Two faces on one sheet" },
        { width: 277, height: 160, across: [
          { width: 137, height: 160, show: serif.view.specimen },
          { width: 135, height: 155, margin: 2.5, down: [
            { width: 135, height: 65, show: serif.view.glyphs },
            { width: 135, height: 90, across: [
              { width: 65, height: 90, down: [
                { width: 65, height: 15, face: sans, points: 14, text: "For reading" },
                { width: 65, height: 75, face: serif, points: 10, text: "A serif for long passages, set small and read at arm's length." },
              ] },
              { width: 66, height: 86, margin: 2, face: sans, points: 9, text: "A sans for labels, captions and anything read at a glance." },
            ] },
          ] },
        ] },
      ] },
    ] });
};

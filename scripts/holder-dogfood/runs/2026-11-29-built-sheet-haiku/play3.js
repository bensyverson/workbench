import { compose } from "kit/compose";
import { face } from "face";
import { sheet } from "sheet";

// As play 2, with a third face, and boxes nested at least three deep: page, across, down, then a text box.
export default () => {
  const serif = face("Serif").family("Serif Text").cut({ weight: 400, slant: false }).cut({ weight: 700, slant: false });
  const sans = face("Sans").family("Sans Text").cut({ weight: 300, slant: false }).cut({ weight: 400, slant: true });
  const mono = face("Mono").family("Mono Text").cut({ weight: 400, slant: false }).cut({ weight: 700, slant: false });

  const page = sheet("page")
    .width(200)
    .faces(serif)
    .faces(sans)
    .faces(mono)
    .page({
      down: [
        { margin: 4, face: serif, size: 30, weight: 700, text: "Three Faces, Nested Boxes" },
        {
          across: [
            {
              margin: 2,
              down: [
                {
                  margin: 1,
                  face: mono,
                  size: 8,
                  weight: 400,
                  text: "Ledger of the harbour, year one. Boats in: 14. Boats out: 11. Lamps lit each night: all of them, as ordered.",
                },
                {
                  margin: 1,
                  face: mono,
                  size: 8,
                  weight: 700,
                  text: "Notes kept by the keeper of the light, who wrote in a small square hand and never once crossed a line out.",
                },
              ],
            },
            {
              margin: 2,
              down: [
                {
                  margin: 1,
                  face: sans,
                  size: 10,
                  weight: 300,
                  text: "The keeper climbed the stair at dusk each day, counted the steps aloud, and lit the lamp at the top before the last of the light had gone from the water below the cliff.",
                },
                {
                  margin: 1,
                  face: sans,
                  size: 10,
                  weight: 400,
                  text: "Those who sailed past at night said the light had a color of its own, a little green at the edge, and that it was the only thing on the coast they trusted to be where it said it was.",
                },
              ],
            },
          ],
        },
        {
          margin: 3,
          face: serif,
          size: 12,
          weight: 400,
          text: "The sheet is finished when the tide is out, and not before; the printer waits on the quay with the ink and the paper, and nobody presses the first copy until the last line has been read aloud at least once.",
        },
      ],
    });

  return compose("play3")
    .part(serif)
    .part(sans)
    .part(mono)
    .part(page)
    .wire(serif.out.measures, page.in.measures.Serif)
    .wire(sans.out.measures, page.in.measures.Sans)
    .wire(mono.out.measures, page.in.measures.Mono);
};

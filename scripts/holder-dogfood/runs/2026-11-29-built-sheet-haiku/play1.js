import { compose } from "kit/compose";
import { face } from "face";
import { sheet } from "sheet";

// One sheet, one face: a headline box above a body box.
export default () => {
  const serif = face("Serif").family("Serif Text").cut({ weight: 400, slant: false }).cut({ weight: 700, slant: false });

  const page = sheet("page")
    .width(180)
    .faces(serif)
    .page({
      down: [
        { margin: 4, face: serif, size: 28, weight: 700, text: "The Quiet Harbour" },
        {
          margin: 2,
          face: serif,
          size: 11,
          weight: 400,
          text: "Before the first boats leave, the water is still enough to hold the lamps of the far shore, and the gulls have not yet begun to argue over the fish left on the quay. A small crowd gathers to watch the tide turn, and nobody speaks until it does.",
        },
      ],
    });

  return compose("play1")
    .part(serif)
    .part(page)
    .wire(serif.out.measures, page.in.measures.Serif);
};

import { compose } from "kit/compose";
import { face } from "face";
import { sheet } from "sheet";

// Two faces: a headline in one, and two columns of body text in the other, each line broken by its own face's measurements.
export default () => {
  const serif = face("Serif").family("Serif Text").cut({ weight: 400, slant: false }).cut({ weight: 700, slant: false });
  const sans = face("Sans").family("Sans Text").cut({ weight: 300, slant: false }).cut({ weight: 400, slant: true });

  const page = sheet("page")
    .width(200)
    .faces(serif)
    .faces(sans)
    .page({
      down: [
        { margin: 4, face: serif, size: 30, weight: 700, text: "Two Columns, Two Faces" },
        {
          across: [
            {
              margin: 2,
              face: sans,
              size: 9,
              weight: 300,
              text: "The mill at the bend of the river stopped in the spring of the year the bridge fell, and for a long time nobody in the valley could agree on whose fault that was. The millers blamed the weather, the carters blamed the bridge, and the children blamed nobody at all, because they had the river to themselves.",
            },
            {
              margin: 2,
              face: sans,
              size: 9,
              weight: 400,
              text: "By the next autumn the water had found a new path around the broken stones, and the reeds had grown up through the old wheel. A boy who fished there each evening said the trout had moved too, and that the big one under the willow now answered to his name, which nobody believed except the boy himself.",
            },
          ],
        },
      ],
    });

  return compose("play2")
    .part(serif)
    .part(sans)
    .part(page)
    .wire(serif.out.measures, page.in.measures.Serif)
    .wire(sans.out.measures, page.in.measures.Sans);
};

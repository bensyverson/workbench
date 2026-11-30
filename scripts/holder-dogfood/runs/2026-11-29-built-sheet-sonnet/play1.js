import { compose } from "kit/compose";
import { face } from "face";
import { sheet } from "sheet";

export default ($) => {
  const serif = face("serif").family("Garamond")
    .cut({ weight: 400, slant: false })
    .cut({ weight: 700, slant: false });
  const page = sheet("page")
    .width(148)
    .face(serif)
    .box({ margin: 10, down: [
      { margin: 2, text: "The Harbor Gazette", face: serif, size: 28, weight: 700 },
      { margin: 2, face: serif, size: 11, weight: 400,
        text: "The ferry returns to its winter timetable on Monday. The first boat leaves at seven, the last at nine, and the midday crossing is withdrawn until the spring." },
    ] });
  return compose("play1")
    .part(serif).part(page)
    .wire(serif.out.measures, page.in.metrics.serif)
    .show(page);
};

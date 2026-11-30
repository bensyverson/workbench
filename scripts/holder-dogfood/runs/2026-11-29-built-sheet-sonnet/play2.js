import { compose } from "kit/compose";
import { face } from "face";
import { sheet } from "sheet";

export default ($) => {
  const display = face("display").family("Didot").cut({ weight: 900, slant: false });
  const text = face("text").family("Caslon")
    .cut({ weight: 400, slant: false })
    .cut({ weight: 400, slant: true });
  const page = sheet("page")
    .width(210)
    .face(display)
    .face(text)
    .box({ margin: 12, down: [
      { margin: 3, text: "Winter on the Water", face: display, size: 36, weight: 900 },
      { across: [
        { margin: 3, face: text, size: 10, weight: 400,
          text: "The ferry returns to its winter timetable on Monday. The first boat leaves at seven, the last at nine, and the midday crossing is withdrawn until the spring." },
        { margin: 3, face: text, size: 10, weight: 400,
          text: "Passengers with bicycles are asked to board early. The ticket office keeps its usual hours, and season passes bought this autumn remain good through April." },
      ] },
    ] });
  return compose("play2")
    .part(display).part(text).part(page)
    .wire(display.out.measures, page.in.metrics.display)
    .wire(text.out.measures, page.in.metrics.text)
    .show(page);
};

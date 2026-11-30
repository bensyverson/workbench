import { compose } from "kit/compose";
import { face } from "face";
import { sheet } from "sheet";

export default ($) => {
  const display = face("display").family("Didot").cut({ weight: 900, slant: false });
  const text = face("text").family("Caslon")
    .cut({ weight: 400, slant: false })
    .cut({ weight: 700, slant: false });
  const mono = face("mono").family("Courier").cut({ weight: 400, slant: false });
  const page = sheet("page")
    .width(210)
    .face(display)
    .face(text)
    .face(mono)
    .box({ margin: 12, down: [
      { margin: 3, text: "Winter on the Water", face: display, size: 36, weight: 900 },
      { across: [
        { margin: 3, face: text, size: 10, weight: 400,
          text: "The ferry returns to its winter timetable on Monday. The first boat leaves at seven, the last at nine, and the midday crossing is withdrawn until the spring." },
        { down: [
          { margin: 3, face: text, size: 10, weight: 400,
            text: "Passengers with bicycles are asked to board early. Season passes bought this autumn remain good through April." },
          { margin: 3, down: [
            { text: "Departures", face: text, size: 12, weight: 700 },
            { across: [
              { text: "07:00 09:30 15:00", face: mono, size: 9, weight: 400 },
              { text: "17:30 19:00 21:00", face: mono, size: 9, weight: 400 },
            ] },
          ] },
        ] },
      ] },
    ] });
  return compose("play3")
    .part(display).part(text).part(mono).part(page)
    .wire(display.out.measures, page.in.metrics.display)
    .wire(text.out.measures, page.in.metrics.text)
    .wire(mono.out.measures, page.in.metrics.mono)
    .show(page);
};

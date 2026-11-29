import { face } from "face";
import { desk } from "desk";
import { sheet } from "../lang.grammar.js";

export default ($) => {
  const display = face("display").family("Playfair Display")
    .cut({ weight: 700, slant: false });
  const body = face("body").family("Source Sans")
    .cut({ weight: 400, slant: false })
    .cut({ weight: 600, slant: false });
  const mono = face("mono").family("Source Code")
    .cut({ weight: 400, slant: false });

  const page = sheet("page")
    .face(display)
    .face(body)
    .face(mono)
    .paper({ width: 210, height: 297 })
    .box({ margin: 12, down: [
      { text: "Open day programme", face: display, size: 34, weight: 700, margin: 3 },
      { across: [
        { text: "Visit the workshops, meet the people who run them and try the tools yourself. Everything is free and nothing needs booking.", face: body, size: 11, weight: 400, margin: 3 },
        { down: [
          { text: "Times", face: body, size: 14, weight: 600, margin: 2 },
          { across: [
            { text: "10:00 12:00 14:00", face: mono, size: 10, weight: 400, margin: 2 },
            { text: "Printing Joinery Weaving", face: body, size: 10, weight: 400, margin: 2 },
          ] },
        ] },
      ] },
    ] });

  return desk("openday")
    .part(display)
    .part(body)
    .part(mono)
    .part(page)
    .wire(display.out.measures, page.in.measures.display)
    .wire(body.out.measures, page.in.measures.body)
    .wire(mono.out.measures, page.in.measures.mono);
};

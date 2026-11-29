import { face } from "face";
import { desk } from "desk";
import { sheet } from "../lang.grammar.js";

export default ($) => {
  const display = face("display").family("Playfair Display")
    .cut({ weight: 700, slant: false });
  const body = face("body").family("Source Sans")
    .cut({ weight: 400, slant: false })
    .cut({ weight: 600, slant: false });

  const page = sheet("page")
    .face(display)
    .face(body)
    .paper({ width: 210, height: 297 })
    .box({ margin: 12, down: [
      { text: "Spring planting guide", face: display, size: 36, weight: 700, margin: 3 },
      { across: [
        { text: "Sow peas and broad beans as soon as the soil can be worked. They stand a light frost and are better for an early start.", face: body, size: 11, weight: 400, margin: 3 },
        { text: "Hold tomatoes and squash indoors until the nights stay mild. Harden them off for a week before they go into open ground.", face: body, size: 11, weight: 400, margin: 3 },
      ] },
    ] });

  return desk("guide")
    .part(display)
    .part(body)
    .part(page)
    .wire(display.out.measures, page.in.measures.display)
    .wire(body.out.measures, page.in.measures.body);
};

import { sheet } from "../sheet.grammar.js";
import { face } from "face";
import { desk } from "desk";

export default ($) => {
  const headline = face("Display").family("Fraunces").cut({ weight: 700, slant: false });
  const body = face("Text").family("Source Serif").cut({ weight: 400, slant: false });

  const page = sheet("Page")
    .face(headline)
    .face(body)
    .paper({ width: 210 })
    .page({
      down: [
        { text: "Spring Fair", face: headline, size: 48, weight: 700, margin: 10 },
        {
          across: [
            { text: "Stalls, music and bread from ten until dusk. Bring a bag for the bread.", face: body, size: 11, weight: 400, margin: 4 },
            { text: "Tickets at the gate. Children under twelve enter free with an adult.", face: body, size: 11, weight: 400, margin: 4 },
          ],
        },
      ],
    });

  return desk("Spread")
    .part(headline)
    .part(body)
    .part(page)
    .wire(headline.out.measures, page.in.measures.Display)
    .wire(body.out.measures, page.in.measures.Text);
};

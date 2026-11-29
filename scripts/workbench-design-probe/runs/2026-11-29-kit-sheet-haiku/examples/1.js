import { sheet } from "../client.grammar.js";

// A flyer: a headline box above a body box.
export default ($) => sheet("flyer")
  .size({ width: 210, height: 297 })
  .style("headline", { family: "Serif", size: 48, weight: "bold" })
  .style("body", { family: "Sans", size: 12, weight: "regular" })
  .story("title", { style: "headline", text: "Open day" })
  .story("details", { style: "body", text: "Saturday 10 to 4. Free entry." })
  .page({
    down: [
      { share: 1, story: "title" },
      { share: 3, story: "details" },
    ],
  });

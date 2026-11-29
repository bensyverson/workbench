import { sheet } from "../client.grammar.js";

// A menu: a title, a thin rule under it, then three columns, each holding one story.
export default ($) => sheet("menu")
  .size({ width: 210, height: 297 })
  .style("title", { family: "Serif", size: 36, weight: "bold" })
  .style("course", { family: "Serif", size: 14, weight: "bold" })
  .style("dish", { family: "Sans", size: 10, weight: "regular" })
  .story("heading", { style: "title", text: "Dinner" })
  .story("starters", { style: "dish", text: "Soup of the day. Bread and butter." })
  .story("mains", { style: "dish", text: "Pie, mash and gravy. Lentil bake." })
  .story("desserts", { style: "dish", text: "Apple crumble. Sorbet." })
  .page({
    down: [
      { share: 1, story: "heading" },
      { share: 0.2, rule: 0.25 },
      {
        share: 8,
        across: [
          { share: 1, story: "starters" },
          { share: 1, story: "mains" },
          { share: 1, story: "desserts" },
        ],
      },
    ],
  });

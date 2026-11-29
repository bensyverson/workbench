import { sheet } from "../client.grammar.js";

export default ($) => sheet("menu")
  .size({ width: 297, height: 210 })
  .style("title", { family: "Didot", size: 30, weight: "bold" })
  .style("course", { family: "Garamond", size: 11, weight: "regular" })
  .story("heading", "title", "The Harbour Table")
  .story("starters", "course", "Starters. Leek soup 7. Smoked mackerel 9.")
  .story("mains", "course", "Mains. Hake with fennel 19. Mushroom pie 16.")
  .story("desserts", "course", "Desserts. Rhubarb fool 7. Cheese 10.")
  .fill({ margin: 12, down: [
    { share: 2, story: "heading" },
    { share: 0.2, rule: 0.25 },
    { share: 10, margin: 3, across: [
      { share: 1, margin: 3, story: "starters" },
      { share: 1, margin: 3, story: "mains" },
      { share: 1, margin: 3, story: "desserts" },
    ] },
  ] });

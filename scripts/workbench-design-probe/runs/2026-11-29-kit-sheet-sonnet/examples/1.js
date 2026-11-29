import { sheet } from "../client.grammar.js";

export default ($) => sheet("flyer")
  .size({ width: 148, height: 210 })
  .style("headline", { family: "Franklin Gothic", size: 42, weight: "black" })
  .style("body", { family: "Garamond", size: 12, weight: "regular" })
  .story("title", "headline", "Spring Plant Sale")
  .story("details", "body", "Saturday 12 April, 9 to 3, in the school yard. Herbs, perennials and tomato starts. Cash or card.")
  .fill({ margin: 10, down: [
    { share: 1, story: "title" },
    { share: 3, story: "details" },
  ] });

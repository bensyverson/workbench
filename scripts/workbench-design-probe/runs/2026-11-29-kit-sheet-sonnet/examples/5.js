import { sheet } from "../client.grammar.js";

export default ($) => sheet("newsletter")
  .size({ width: 210, height: 297 })
  .style("masthead", { family: "Bodoni", size: 36, weight: "black" })
  .style("headline", { family: "Bodoni", size: 18, weight: "bold" })
  .style("body", { family: "Minion", size: 10, weight: "regular" })
  .style("caption", { family: "Univers", size: 8, weight: "light" })
  .story("masthead", "masthead", "The Parish Post")
  .story("dateline", "caption", "Number 41, April")
  .story("leadHead", "headline", "Footbridge to reopen")
  .story("lead", "body", "The footbridge over the mill race will reopen in May after six months of repairs.")
  .story("sideHead", "headline", "Dates")
  .story("dates", "body", "3 May, fete. 10 May, walk. 17 May, council meets.")
  .story("note", "caption", "All welcome.")
  .story("contact", "caption", "Write to the editor at the library desk.")
  .fill({ margin: 12, down: [
    { share: 2, down: [
      { share: 3, story: "masthead" },
      { share: 1, story: "dateline" },
    ] },
    { share: 0.2, rule: 0.5 },
    { share: 12, across: [
      { share: 2, down: [
        { share: 1, story: "leadHead" },
        { share: 6, margin: 2, story: "lead" },
      ] },
      { share: 0.1, rule: 0.2 },
      { share: 1, margin: 2, down: [
        { share: 1, story: "sideHead" },
        { share: 4, across: [
          { share: 0.1, rule: 1 },
          { share: 5, margin: 2, down: [
            { share: 4, story: "dates" },
            { share: 1, story: "note" },
          ] },
        ] },
      ] },
    ] },
    { share: 1, story: "contact" },
  ] });

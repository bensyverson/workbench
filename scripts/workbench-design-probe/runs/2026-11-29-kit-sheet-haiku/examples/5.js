import { sheet } from "../client.grammar.js";

// A newsletter page, nested six boxes deep at the deepest story:
// page > down > across > margin box > down > story box.
export default ($) => sheet("newsletter")
  .size({ width: 210, height: 297 })
  .style("masthead", { family: "Serif", size: 40, weight: "bold" })
  .style("kicker", { family: "Sans", size: 8, weight: "bold" })
  .style("headline", { family: "Serif", size: 20, weight: "bold" })
  .style("body", { family: "Serif", size: 10, weight: "regular" })
  .style("caption", { family: "Sans", size: 8, weight: "regular" })
  .story("masthead", { style: "masthead", text: "The Parish Gazette" })
  .story("issue", { style: "kicker", text: "Issue 12, spring" })
  .story("lead", { style: "headline", text: "New roof for the hall" })
  .story("lead_body", { style: "body", text: "Work starts in May and the hall stays open throughout." })
  .story("column_a", { style: "body", text: "The choir meets on Thursdays at seven." })
  .story("column_b", { style: "body", text: "Donations for the garden fund are still welcome." })
  .story("photo_caption", { style: "caption", text: "The hall in April, before the scaffolding." })
  .page({
    down: [
      { share: 1, story: "masthead" },
      { share: 0.4, rule: 0.5 },
      {
        share: 12,
        across: [
          {
            share: 2,
            margin: 2,
            down: [
              { share: 1, story: "issue" },
              { share: 6, story: "lead" },
              { share: 1, story: "photo_caption" },
            ],
          },
          {
            share: 3,
            margin: 2,
            down: [
              { share: 1, story: "lead_body" },
              { share: 0.2, rule: 0.25 },
              {
                share: 4,
                across: [
                  { share: 1, margin: 1, down: [{ share: 1, story: "column_a" }] },
                  { share: 1, margin: 1, down: [{ share: 1, story: "column_b" }] },
                ],
              },
            ],
          },
        ],
      },
    ],
  });

import { sheet } from "../client.grammar.js";

// A story is poured into one box, so each of the twelve labels gets its own two stories,
// made at build time from the one text.
export default ($) => {
  const labels = sheet("labels")
    .size({ width: 210, height: 297 })
    .style("maker", { family: "Futura", size: 14, weight: "bold" })
    .style("detail", { family: "Futura", size: 9, weight: "regular" });
  const rows = [0, 1, 2, 3].map((r) => ({ share: 1, across: [0, 1, 2].map((c) => {
    const n = r * 3 + c + 1;
    labels
      .story("maker" + n, "maker", "Hill Farm Honey")
      .story("detail" + n, "detail", "Raw wildflower honey, 340 g");
    return { share: 1, down: [
      { share: 1, margin: 4, down: [
        { share: 3, story: "maker" + n },
        { share: 2, story: "detail" + n },
      ] },
    ] };
  }) }));
  return labels.fill({ margin: 8, down: rows });
};

import { sheet } from "../client.grammar.js";

// A label sheet: a grid of 3 across and 4 down. Each cell holds a small box with a margin,
// and inside it the same two-line layout: a box down holding a name line and an address line.
// A story goes in exactly one box, so each label line is its own story. The layout repeats;
// the text does not: each cell's lines are a mail-merge record with their own words.
const people = [
  ["Ada Lovelace", "1 Analytical Way"],
  ["Alan Turing", "2 Bletchley Road"],
  ["Grace Hopper", "3 Compiler Close"],
  ["Edsger Dijkstra", "4 Structured Lane"],
  ["Barbara Liskov", "5 Abstraction Row"],
  ["Donald Knuth", "6 Literate Street"],
  ["Ken Thompson", "7 Unix Terrace"],
  ["Dennis Ritchie", "8 Kernel Gardens"],
  ["Margaret Hamilton", "9 Apollo Avenue"],
  ["John McCarthy", "10 Lisp Crescent"],
  ["Frances Allen", "11 Optimiser Place"],
  ["Tony Hoare", "12 Quicksort Mews"],
];

export default ($) => {
  const b = sheet("labels")
    .size({ width: 210, height: 297 })
    .style("name", { family: "Sans", size: 9, weight: "bold" })
    .style("address", { family: "Sans", size: 8, weight: "regular" });
  const rows = [];
  for (let r = 0; r < 4; r++) {
    const across = [];
    for (let c = 0; c < 3; c++) {
      const n = r * 3 + c;
      const [who, where] = people[n];
      b.story(`name${n + 1}`, { style: "name", text: who });
      b.story(`address${n + 1}`, { style: "address", text: where });
      across.push({
        share: 1,
        margin: 3,
        down: [
          { share: 1, story: `name${n + 1}` },
          { share: 1, story: `address${n + 1}` },
        ],
      });
    }
    rows.push({ share: 1, across });
  }
  return b.page({ down: rows });
};

import { sheet } from "../client.grammar.js";

// A ticket: a stub on the left, a vertical rule (a rule across a row, not under a title),
// and the event on the right.
//
// REFUSED: a story that runs on from one box into the next (the event text continuing into a
// second panel on the back). A story is poured into exactly one box, and the language has no way
// to say "continues in" or to split one story over two boxes. The part that fits is the Program
// below; the continuation was not written, since pouring the same story into a second box is the
// mistake the language refuses.

export default ($) => sheet("ticket")
  .size({ width: 99, height: 210 })
  .style("stub", { family: "Sans", size: 14, weight: "bold" })
  .style("main", { family: "Serif", size: 18, weight: "bold" })
  .story("admit", { style: "stub", text: "ADMIT ONE" })
  .story("event", { style: "main", text: "Brass band, Saturday 7pm" })
  .page({
    across: [
      { share: 1, margin: 4, story: "admit" },
      { share: 0.1, rule: 0.3 },
      { share: 3, margin: 4, story: "event" },
    ],
  });

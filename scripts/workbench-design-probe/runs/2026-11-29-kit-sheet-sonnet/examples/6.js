import { sheet } from "../client.grammar.js";

// A raffle ticket: a rule inside an across (an upright tear line), a stub beside the body,
// and a spacer used to push text to the foot.
export default ($) => sheet("ticket")
  .size({ width: 150, height: 60 })
  .style("event", { family: "Clarendon", size: 18, weight: "bold" })
  .style("fine", { family: "Univers", size: 7, weight: "regular" })
  .story("stubNumber", "event", "0147")
  .story("stubName", "fine", "Name and telephone")
  .story("eventName", "event", "Summer Raffle")
  .story("number", "fine", "Ticket 0147. Drawn 21 June.")
  .fill({ margin: 3, across: [
    { share: 1, down: [
      { share: 1, story: "stubNumber" },
      { share: 2, spacer: true },
      { share: 1, story: "stubName" },
    ] },
    { share: 0.1, rule: 0.2 },
    { share: 3, margin: 4, down: [
      { share: 2, story: "eventName" },
      { share: 2, spacer: true },
      { share: 1, story: "number" },
    ] },
  ] });

// REFUSED: the tear line is perforated (dashed), and a rule has only a thickness:
//   { share: 0.1, rule: 0.2, dashed: true }
// Nor can the prize drawing sit on the ticket: a box holds no picture:
//   { share: 2, image: "prize.png" }

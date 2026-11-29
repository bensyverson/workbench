import { tone } from "tone";
import { steps } from "steps";
import { screen } from "../lang.grammar.js";

export default ($) => {
  const beat = steps("beat").row("kick", [1, 0, 0, 0]).tempo(120);
  const lead = tone("lead").wave("saw").level(0.5);
  return screen("play")
    .hold(beat)
    .hold(lead)
    .connect(beat.out.hit, lead.in.note)
    .arrange({ row: [
      { share: 1, of: { column: [
        { share: 1, of: beat.view.grid },
        { share: 1, of: lead.view.keys },
      ] } },
      { share: 1, of: { tabs: [
        { share: 1, of: "text" },
        { share: 1, of: "problems" },
      ] } },
    ] });
};

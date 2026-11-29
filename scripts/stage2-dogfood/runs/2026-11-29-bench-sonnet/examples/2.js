import { tone } from "tone";
import { steps } from "steps";
import { screen, row, column, tabs, show, text } from "../lang.grammar.js";

export default ($) => {
  const beat = steps("beat")
    .row("kick", [1, 0, 0, 0, 1, 0, 0, 0])
    .row("snare", [0, 0, 1, 0, 0, 0, 1, 0])
    .tempo(110);
  const lead = tone("lead").wave("saw").level(0.7);

  return screen("duo")
    .part(beat)
    .part(lead)
    .wire(beat.out.hit, lead.in.note)
    .layout(row(
      column({ share: 2 },
        show(beat.view.grid),
        show(lead.view.keys)),
      tabs(
        text(beat),
        text(lead))));
};

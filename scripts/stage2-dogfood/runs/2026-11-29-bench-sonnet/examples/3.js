import { tone } from "tone";
import { steps } from "steps";
import { screen, row, column, tabs, show, text, problems } from "../lang.grammar.js";

export default ($) => {
  const beat = steps("beat")
    .row("low", [1, 0, 0, 1, 0, 0, 1, 0])
    .row("high", [0, 0, 1, 0, 0, 1, 0, 1])
    .tempo(96);
  const lead = tone("lead").wave("saw").level(0.6);
  const bass = tone("bass").wave("sine").level(0.5);

  return screen("trio")
    .part(beat)
    .part(lead)
    .part(bass)
    .wire(beat.out.hit, lead.in.note)
    .wire(beat.out.hit, bass.in.note)
    .wire(beat.out.position, bass.param.level, { delay: true })
    .layout(column(
      show({ share: 2 }, beat.view.grid),
      row({ share: 3 },
        column({ share: 2 },
          tabs(
            row(
              show(lead.view.keys),
              show(lead.view.scope)),
            text(lead),
            problems(lead)),
          tabs(
            row(
              show(bass.view.keys),
              show(bass.view.scope)),
            text(bass),
            problems(bass))),
        tabs(
          text(beat),
          problems(beat)))));
};

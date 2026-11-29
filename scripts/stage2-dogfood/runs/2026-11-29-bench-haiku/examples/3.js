import { tone } from "tone";
import { steps } from "steps";
import { screen } from "../lang.grammar.js";

export default ($) => {
  const beat = steps("beat").row("kick", [1, 0, 0, 0]).tempo(120);
  const bass = tone("bass").wave("sine").level(0.4);
  const lead = tone("lead").wave("saw").level(0.5);
  return screen("trio")
    .hold(beat)
    .hold(bass)
    .hold(lead)
    .connect(beat.out.hit, bass.in.note)
    .connect(beat.out.hit, lead.in.note)
    .connect(beat.out.position, lead.param.level, { delay: true })
    .arrange({ column: [
      { share: 2, of: { row: [
        { share: 1, of: { column: [
          { share: 1, of: bass.view.scope },
          { share: 1, of: bass.view.keys },
        ] } },
        { share: 1, of: { tabs: [
          { share: 1, of: { row: [
            { share: 1, of: lead.view.keys },
            { share: 1, of: lead.view.scope },
          ] } },
          { share: 1, of: "text" },
        ] } },
      ] } },
      { share: 1, of: { row: [
        { share: 2, of: beat.view.grid },
        { share: 1, of: "problems" },
      ] } },
    ] });
};

import { compose, page } from "kit/compose";
import { pianoroll } from "pianoroll";

export default () => {
  const roll = pianoroll("tune")
    .beats(64)
    .tempo(110)
    .group(4)
    .range({ low: "C3", high: "C5" })
    .note("C3", { at: 0, beats: 8 })
    .note("E4", { at: 0, beats: 2 })
    .note("G4", { at: 2, beats: 2 })
    .note("C5", { at: 4, beats: 4 })
    .note("F3", { at: 8, beats: 8 })
    .note("A4", { at: 8, beats: 3 })
    .note("F4", { at: 12, beats: 4 })
    .note("G3", { at: 60, beats: 4 })
    .note("B4", { at: 62, beats: 2 });
  return compose("piano-roll")
    .part(roll)
    .wire(page.out.cell, roll.in.cell)
    .wire(page.out.stretch, roll.in.stretch)
    .show(roll.view.roll);
};

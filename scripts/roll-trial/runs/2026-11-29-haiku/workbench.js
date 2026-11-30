import { compose, page } from "kit/compose";
import { roll } from "pianoroll";

// One part of the piano roll package, wired to what a person plays on the page.
export default ($) => {
  const verse = roll("verse")
    .span(16)
    .tempo(120)
    .range({ low: 48, high: 72 })
    .note({ pitch: 60, start: 0, length: 2 })
    .note({ pitch: 64, start: 2, length: 2 });

  return compose("pianoroll")
    .part(verse)
    .wire(page.out.cell, verse.in.cell)
    .wire(page.out.handle, verse.in.handle)
    .show(verse);
};

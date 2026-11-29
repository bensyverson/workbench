import { compose, page, split, stack, tabs } from "kit/compose";
import { voice } from "voice";
import { mixer } from "mixer";
import { keys } from "keys";

// The FM trio: three voices, a step sequencer that plays the lead, and a mixer. Time is the display's frames.
export default () => {
  const lead = voice("lead").param("cutoff", { value: 1200, min: 20, max: 2000 });
  const pad = voice("pad").param("cutoff", { value: 600, min: 20, max: 2000 });
  const bass = voice("bass").param("cutoff", { value: 150, min: 20, max: 2000 });
  const seq = keys("seq").step(60, 0.9).step(64, 0.6).step(67, 0.8).step(72, 0.5);
  const mix = mixer("mix");

  // The meter is three cells of 20 panel units, in the top right corner of the lead's face.
  const faces = split("column", [1, 1, 1],
    stack(lead.view.face, mix.view.meter),
    pad.view.face,
    bass.view.face);
  const side = tabs(seq.view.roll, mix.view.strip, "controls");

  return compose("fm-trio")
    .clock("display")
    .part(lead).part(pad).part(bass).part(seq).part(mix)
    .frame(mix.frame.cell, lead.frame.face, { scale: 20, anchor: ["max", "min"] })
    .wire(seq.out.played, lead.in.note, { rename: { key: "pitch", velocity: "level" } })
    .wire(lead.out.signal, mix.in.a)
    .wire(pad.out.signal, mix.in.b)
    .wire(bass.out.signal, mix.in.c)
    .wire(page.out.depth, lead.in.depth)
    .wire(page.out.depth, pad.in.depth)
    .wire(page.out.depth, bass.in.depth)
    .wire(page.out.level, mix.in.level)
    .show(split("row", [3, 1], faces, side));
};

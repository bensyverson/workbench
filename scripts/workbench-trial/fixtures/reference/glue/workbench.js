// The workbench trial's reference solution in today's glue form. Written by the harness's builder to test the
// checker; never a leg's input.
import { compose, page, split, stack, tabs } from "kit/compose";
import { voice } from "voice";
import { mixer } from "mixer";
import { keys } from "keys";

export default () => {
  const lead = voice("lead").param("cutoff", { value: 1200, min: 20, max: 2000 });
  const pad = voice("pad").param("cutoff", { value: 600, min: 20, max: 2000 });
  const bass = voice("bass").param("cutoff", { value: 150, min: 20, max: 2000 });
  const seq = keys("seq").step(60, 0.9).step(64, 0.6).step(67, 0.8).step(72, 0.5);
  const mix = mixer("mix");
  return compose("fm-trio").part(lead).part(pad).part(bass).part(seq).part(mix)
    .clock("display")
    .wire(seq.out.played, lead.in.note, { rename: { key: "pitch", velocity: "level" } })
    .wire(page.out.depth, lead.in.depth)
    .wire(page.out.depth, pad.in.depth)
    .wire(page.out.depth, bass.in.depth)
    .wire(page.out.level, mix.in.level)
    .wire(lead.out.signal, mix.in.a)
    .wire(pad.out.signal, mix.in.b)
    .wire(bass.out.signal, mix.in.c)
    .frame(mix.frame.cell, lead.frame.face, { scale: 20, anchor: ["max", "min"] })
    .show(split("row", [3, 1],
      split("column", [1, 1, 1], stack(lead.view.face, mix.view.meter), pad.view.face, bass.view.face),
      tabs(seq.view.roll, mix.view.strip, "controls")));
};

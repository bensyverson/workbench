import { workbench, page } from "workbench";
import { voice } from "voice";
import { mixer } from "mixer";
import { keys } from "keys";

export default ($) => {
  const lead = voice("lead").param("cutoff", { value: 1200, min: 20, max: 2000 });
  const pad = voice("pad").param("cutoff", { value: 600, min: 20, max: 2000 });
  const bass = voice("bass").param("cutoff", { value: 150, min: 20, max: 2000 });
  const seq = keys("seq")
    .step(60, 0.9)
    .step(64, 0.6)
    .step(67, 0.8)
    .step(72, 0.5);
  const mix = mixer("mix");

  return workbench("fm-trio")
    .clock("display")
    .part(lead)
    .part(pad)
    .part(bass)
    .part(seq)
    .part(mix)
    // The meter's cells are 20 face units, in the face's top right corner.
    .edge(mix.frame.cell, lead.frame.face, { scale: 20, anchor: ["max", "min"] })
    .wire(seq.out.played, lead.in.note, { rename: { key: "pitch", velocity: "level" } })
    .wire(lead.out.signal, mix.in.a)
    .wire(pad.out.signal, mix.in.b)
    .wire(bass.out.signal, mix.in.c)
    // One shared depth Control; each voice's cutoff is its own and needs no wire.
    .wire(page.out.depth, lead.in.depth)
    .wire(page.out.depth, pad.in.depth)
    .wire(page.out.depth, bass.in.depth)
    .wire(page.out.level, mix.in.level)
    .stack("leadStack", [lead.view.face, mix.view.meter])
    .split("voices", "column", [1, 1, 1], ["leadStack", pad.view.face, bass.view.face])
    .tabs("side", [seq.view.roll, mix.view.strip, "controls"])
    .split("main", "row", [3, 1], ["voices", "side"])
    .show("main");
};

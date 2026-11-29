// An FM synth sketch: two voices of one package and a mixer. Neither a founding example nor a trial. The depth
// Control is shared by name and wired to both voices; each voice's cutoff is its own (its UI gives it `to`); the
// mixer's level is the mixer's.
import { workbench, page } from "workbench";
import { voice } from "voice";
import { mixer } from "mixer";

export default ($) => {
  const lead = voice("lead").param("cutoff", { value: 880, min: 20, max: 2000 });
  const bass = voice("bass").param("cutoff", { value: 110, min: 20, max: 2000 });
  const mix = mixer("mix");
  return workbench("fm-duo")
    .clock("display")
    .part(lead)
    .part(bass)
    .part(mix)
    .wire(page.out.depth, lead.in.depth)
    .wire(page.out.depth, bass.in.depth)
    .wire(page.out.tag, lead.in.tag)
    .wire(page.out.tag, bass.in.tag)
    .wire(page.out.level, mix.in.level)
    .wire(lead.out.depth, mix.in.a)
    .wire(bass.out.depth, mix.in.b)
    .split("voices", "column", [1, 1], [lead.view.face, bass.view.face])
    .tabs("side", [mix.view.meter, "controls"])
    .split("root", "row", [2, 1], ["voices", "side"])
    .show("root");
};

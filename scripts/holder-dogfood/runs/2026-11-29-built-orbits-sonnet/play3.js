import { compose } from "kit/compose";
import { orbits } from "orbits";
import { tone } from "tone";
import { drums } from "drums";

export default () => {
  const lead = tone("lead").wave("sine");
  const bass = tone("bass").wave("saw");
  const kit = drums("kit").pad("kick", { decay: 0.3 }).pad("snare", { decay: 0.2 });
  const loop = orbits("loop")
    .instrument(lead)
    .instrument(bass)
    .instrument(kit)
    .orbit("bar", { radius: 3, beats: 4 })
    .orbit("half", { radius: 2, beats: 2 })
    .orbit("pulse", { radius: 1, beats: 1 })
    .marker("bar", { at: 0, play: lead.in.note, values: { pitch: 72 } })
    .marker("bar", { at: 180, play: lead.in.note, values: { pitch: 76 } })
    .marker("half", { at: 0, play: kit.in.hit, values: { drum: "kick" } })
    .marker("half", { at: 180, play: kit.in.hit, values: { drum: "snare" } })
    .marker("pulse", { at: 0, play: bass.in.note, values: { pitch: 36, velocity: 0.8 } });

  return compose("play3")
    .part(lead)
    .part(bass)
    .part(kit)
    .part(loop)
    .wire(loop.out.play.kit.hit, kit.in.hit, { delay: true })
    .wireEach(loop.out.play);
};

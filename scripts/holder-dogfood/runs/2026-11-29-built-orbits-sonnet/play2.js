import { compose } from "kit/compose";
import { orbits } from "orbits";
import { tone } from "tone";
import { drums } from "drums";

export default () => {
  const lead = tone("lead").wave("sine");
  const kit = drums("kit").pad("kick", { decay: 0.3 }).pad("snare", { decay: 0.2 });
  const loop = orbits("loop")
    .instrument(lead)
    .instrument(kit)
    .orbit("bar", { radius: 2, beats: 4 })
    .orbit("half", { radius: 1, beats: 2 })
    .marker("bar", { at: 0, play: lead.in.note, values: { pitch: 60 } })
    .marker("bar", { at: 180, play: lead.in.note, values: { pitch: 64 } })
    .marker("half", { at: 0, play: kit.in.hit, values: { drum: "kick" } })
    .marker("half", { at: 180, play: kit.in.hit, values: { drum: "snare" } });

  return compose("play2")
    .part(lead)
    .part(kit)
    .part(loop)
    .wireEach(loop.out.play);
};

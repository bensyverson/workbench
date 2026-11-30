import { compose } from "kit/compose";
import { orbits } from "orbits";
import { tone } from "tone";

export default () => {
  const lead = tone("lead").wave("sine");
  const loop = orbits("loop")
    .instrument(lead)
    .orbit("slow", { radius: 2, beats: 4 })
    .orbit("fast", { radius: 1, beats: 2 })
    .marker("slow", { at: 0, play: lead.in.note, values: { pitch: 60 } })
    .marker("slow", { at: 180, play: lead.in.note, values: { pitch: 67 } })
    .marker("fast", { at: 90, play: lead.in.note, values: { pitch: 72, velocity: 0.5 } });

  return compose("play1")
    .part(lead)
    .part(loop)
    .wireEach(loop.out.play);
};

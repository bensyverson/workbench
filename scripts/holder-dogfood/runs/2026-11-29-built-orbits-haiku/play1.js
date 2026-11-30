import { compose } from "kit/compose";
import { orbit } from "orbit";
import { tone } from "tone";

// Two orbits, three markers, all playing one tone.
export default ($) => {
  const synth = tone("synth").wave("sine");
  const rings = orbit("rings")
    .instrument(synth)
    .orbit("low", { radius: 1, period: 4 })
    .orbit("high", { radius: 2, period: 2 })
    .marker("low", 0, synth.in.note, { pitch: 48, velocity: 0.8 })
    .marker("low", 180, synth.in.note, { pitch: 55 })
    .marker("high", 90, synth.in.note, { pitch: 67 });

  return compose("play1")
    .part(rings)
    .part(synth)
    .wireEach(rings.out.plays)
    .show(rings);
};

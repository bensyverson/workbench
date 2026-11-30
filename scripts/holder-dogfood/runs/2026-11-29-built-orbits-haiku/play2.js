import { compose } from "kit/compose";
import { orbit } from "orbit";
import { tone } from "tone";
import { drums } from "drums";

// Notes on a tone; kicks and snares on drums.
export default ($) => {
  const synth = tone("synth").wave("saw");
  const kit = drums("kit").pad("kick", { decay: 0.4 }).pad("snare", { decay: 0.2 });
  const rings = orbit("rings")
    .instrument(synth)
    .instrument(kit)
    .orbit("bass", { radius: 1, period: 4 })
    .orbit("lead", { radius: 2, period: 2 })
    .marker("bass", 0, synth.in.note, { pitch: 48, velocity: 0.8 })
    .marker("bass", 180, kit.in.hit, { drum: "kick" })
    .marker("lead", 90, synth.in.note, { pitch: 67 })
    .marker("lead", 270, kit.in.hit, { drum: "snare" });

  return compose("play2")
    .part(rings)
    .part(synth)
    .part(kit)
    .wireEach(rings.out.plays)
    .show(rings);
};

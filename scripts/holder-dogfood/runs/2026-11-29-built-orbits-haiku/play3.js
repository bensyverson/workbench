import { compose } from "kit/compose";
import { orbit } from "orbit";
import { tone } from "tone";
import { drums } from "drums";

// As play2, with a second tone; what is played on the drums arrives one step late.
export default ($) => {
  const bassSynth = tone("bass").wave("saw");
  const leadSynth = tone("lead").wave("sine");
  const kit = drums("kit").pad("kick", { decay: 0.4 }).pad("snare", { decay: 0.2 });
  const rings = orbit("rings")
    .instrument(bassSynth)
    .instrument(leadSynth)
    .instrument(kit)
    .orbit("bass", { radius: 1, period: 4 })
    .orbit("lead", { radius: 2, period: 2 })
    .marker("bass", 0, bassSynth.in.note, { pitch: 48, velocity: 0.8 })
    .marker("bass", 180, kit.in.hit, { drum: "kick" })
    .marker("lead", 90, leadSynth.in.note, { pitch: 67 })
    .marker("lead", 270, kit.in.hit, { drum: "snare" });

  return compose("play3")
    .part(rings)
    .part(bassSynth)
    .part(leadSynth)
    .part(kit)
    .wireEach(rings.out.plays)
    .wire(rings.out.plays.kit.hit, kit.in.hit, { delay: true })
    .show(rings);
};

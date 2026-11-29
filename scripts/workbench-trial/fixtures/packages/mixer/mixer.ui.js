import { defineUI } from "kit/define";
import { mixer } from "./mixer.grammar.js";

// Two views: the meter (in cells, three wide and one high) and the strip, the mixer's own panel.
export const mixerUI = defineUI(mixer, {
  views: {
    meter: { element: "mixer-meter", module: "./mixer-meter.js", label: "Meter", frame: "cell", reads: { mix: (s) => s.mix } },
    strip: { element: "mixer-strip", module: "./mixer-strip.js", label: "Strip", reads: { mix: (s) => s.mix, level: (s) => s.level } },
  },
  controls: { level: { kind: "number", min: 0, max: 2, value: 1, label: "Level" } },
});

import { defineUI } from "kit/define";
import { transport } from "./transport.grammar.js";

export const transportUI = defineUI(transport, {
  views: { playhead: { render: "./playhead.js", frame: "bar", label: "Playhead" } },
  controls: { tempo: { kind: "number", label: "Tempo", min: 40, max: 240, value: 120 } },
  grips: { seek: { kind: "length", at: (s) => [s.beat, 0.5], axis: () => [1, 0], to: (s) => s.target, label: "beat" } },
});

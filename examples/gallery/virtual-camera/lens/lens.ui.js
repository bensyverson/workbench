import { defineUI } from "kit/define";
import { lens } from "./lens.grammar.js";

export const lensUI = defineUI(lens, {
  views: {
    controls_panel: { panel: "./panel.js", label: "Lens" },
    iris: { render: "./iris.js", label: "Aperture" },
  },
  controls: {
    adjust: { kind: "record", label: "Lens settings" },
    choose: { kind: "record", label: "Preset" },
    nudge: {
      kind: "buttons",
      label: "Lens keys",
      buttons: ["nearer", "farther", "wider", "narrower", "zoomIn", "zoomOut"],
      keys: { nearer: ["KeyA"], farther: ["KeyD"], wider: ["KeyQ"], narrower: ["KeyE"], zoomIn: ["KeyW"], zoomOut: ["KeyS"] },
    },
  },
});

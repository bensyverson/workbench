import { defineUI } from "kit/define";
import { scene } from "./scene.grammar.js";

export const sceneUI = defineUI(scene, {
  views: {
    picture: { render: "./picture.js", frame: "image", label: "Picture" },
    top: { render: "./map.js", frame: "map", label: "Top view" },
    objects: { panel: "./objects.js", label: "Objects" },
  },
  controls: {
    move: { kind: "record", label: "Move a shape" },
    select: { kind: "record", label: "Select a shape" },
    edit: { kind: "record", label: "Edit a shape" },
    ask: { kind: "record", label: "Focus on a shape" },
    tap: { kind: "record", label: "Tap to focus" },
    reset: { kind: "record", label: "Reset the scene" },
  },
});

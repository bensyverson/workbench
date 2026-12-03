import { defineUI, split } from "kit/define";
import { bounce } from "./bounce.grammar.js";

export const bounceUI = defineUI(bounce, {
  views: {
    box: { render: "./box.js", frame: "box", label: "Room" },
    deck: { panel: "./deck.js", label: "Room settings" },
  },
  layout: split("row", [2, 1], "box", "deck"),
  controls: {
    fling: { kind: "record", label: "Launch" },
    pop: { kind: "record", label: "Remove" },
    kick: { kind: "buttons", label: "Kick", buttons: ["kick"], keys: { kick: ["Space"] } },
    clear: { kind: "buttons", label: "Reset shapes", buttons: ["clear"] },
    shape: { kind: "choice", label: "Next shape", options: ["circle", "square", "triangle"], value: "circle" },
    pitch: { kind: "number", label: "Next note", min: 36, max: 96, step: 1, value: 72 },
  },
  grips: {
    peg: { each: "pegs", kind: "translate", label: "Peg", step: 1, at: (p) => [p.x, p.y], to: (p) => p.address },
  },
});

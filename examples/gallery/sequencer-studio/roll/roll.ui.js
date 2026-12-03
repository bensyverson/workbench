import { defineUI, split } from "kit/define";
import { roll } from "./roll.grammar.js";

export const rollUI = defineUI(roll, {
  views: {
    keys: { render: "./keys.js", label: "Piano roll" },
    desk: { panel: "./desk.js", label: "Roll settings" },
  },
  layout: split("column", [3, 1], "keys", "desk"),
  controls: {
    scale: { kind: "choice", label: "Scale", options: ["chromatic", "major", "minor", "pentatonic"], value: "pentatonic" },
    freeze: { kind: "toggle", label: "Freeze", value: false, keys: ["KeyF"] },
    wipe: { kind: "buttons", label: "Wipe", buttons: ["wipe"] },
    mute: { kind: "record", label: "Mute" },
  },
});

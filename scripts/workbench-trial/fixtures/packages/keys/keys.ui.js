import { defineUI } from "kit/define";
import { keys } from "./keys.grammar.js";

// One view: the roll, the steps with the one playing marked.
export const keysUI = defineUI(keys, {
  views: { roll: { element: "keys-roll", module: "./keys-roll.js", label: "Roll", reads: { at: (s) => s.at, beat: (s) => s.beat } } },
});

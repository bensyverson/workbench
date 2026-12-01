// @ts-nocheck
import { defineUI, split } from "kit/define";
import { wordlay } from "./wordlay.grammar.js";
import { DEFAULT_TEXT } from "./defaults.js";

export const wordUI = defineUI(wordlay, {
  views: { words: { panel: "./words.js", label: "Words" } },
  layout: split("row", [1, 1], "controls", "words"),
  controls: {
    text: { kind: "text", label: "Text", value: DEFAULT_TEXT, lines: 6, max: 4000 },
  },
});

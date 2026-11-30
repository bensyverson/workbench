import { defineDialect, exact } from "kit/define";

// One line of words, such as a caption.
export const labelDialect = defineDialect({
  name: "label",
  numberType: "f64",
  text: (s) => `shown ${s.shown}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { shown: "f64", words: "str", source: "str" },
  frames: { card: { dims: 2, note: "pixels from the caption's top left corner", extent: () => ({ min: [0, 0], max: [240, 32] }) } },
});

import { defineDialect, exact, list, struct } from "kit/define";

// A bar figure.
export const chartDialect = defineDialect({
  name: "chart",
  numberType: "f64",
  text: (s) => `shown ${s.shown}`,
  targets: { js: { accepts: "*", compare: exact() } },
  // each bar as the view draws it: where it is, how tall, and the argument a drag of it writes
  state: { shown: "f64", bars: list(struct({ x: "f64", value: "f64", target: "str" }), 32) },
  frames: { plot: { dims: 2, note: "pixels from the figure's top left corner", extent: () => ({ min: [0, 0], max: [320, 200] }) } },
});

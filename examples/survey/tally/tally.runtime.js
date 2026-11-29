import { defineRuntime } from "kit/define";
import { tally } from "./tally.grammar.js";

// One step: every find that arrived is counted and its points added; the number left is whatever its input holds.
export const tallyRuntime = defineRuntime(tally, {
  clock: () => ({ tick: 1 / 30 }),
  init: (record) => ({ title: record.title, found: 0, points: 0, left: 0 }),
  step: (s, { inputs }) => ({
    title: s.title,
    found: s.found + inputs.mark.length,
    points: s.points + inputs.mark.reduce((sum, m) => sum + m.points, 0),
    left: inputs.left,
  }),
  events: { in: { mark: 8 } },
});

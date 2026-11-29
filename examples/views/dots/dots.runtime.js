import { defineRuntime } from "kit/define";
import { dots } from "./dots.grammar.js";

// Each dot sits where its record puts it, and carries the addresses of its call's arguments, which its Grip and a
// view's wb-edit write to. A poke adds its strength to the count.
export const dotsRuntime = defineRuntime(dots, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { poke: 8 } },
  init: (record) => ({
    poked: 0,
    dots: (record.dot ?? []).map((d, i) => ({ x: d.at[0], y: d.at[1], r: d.r, radius: `arg.${record.name}.dot#${i}:0.r`, at: `arg.${record.name}.dot#${i}:0.at` })),
  }),
  step: (s, { inputs }) => ({ ...s, poked: s.poked + inputs.poke.reduce((sum, p) => sum + p.value, 0) }),
});

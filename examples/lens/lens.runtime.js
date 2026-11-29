import { defineRuntime } from "kit/define";
import { lens } from "./lens.grammar.js";

// Each lens sits where its record puts it; its Grips' targets are the addresses of its call's arguments (a Ref id's
// #n counts the calls of one slot). Nothing moves by itself: a drag rebuilds the record, and init reads the new one.
export const lensRuntime = defineRuntime(lens, {
  clock: () => ({ tick: 1 / 30 }),
  init: (record) => ({
    lenses: (record.lens ?? []).map((l, i) => ({ x: l.at[0], y: l.at[1], r: l.radius, radius: `arg.${record.name}.lens#${i}:0.radius`, at: `arg.${record.name}.lens#${i}:0.at` })),
  }),
  step: (s) => s,
});

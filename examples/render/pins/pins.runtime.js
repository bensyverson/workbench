import { defineRuntime } from "kit/define";
import { pins } from "./pins.grammar.js";

// Each pin sits where its record puts it and carries the address of its call's argument, which its Grip writes to.
// Each Control's last record of a step is the value in force.
const last = (records, was) => (records.length ? records[records.length - 1].value : was);

export const pinsRuntime = defineRuntime(pins, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { title: 8, gain: 8, on: 8, mode: 8 } },
  init: (record) => ({
    title: "", gain: 0.5, on: false, mode: "soft",
    pins: (record.pin ?? []).map((p, i) => ({ x: p.at[0], y: p.at[1], at: `arg.${record.name}.pin#${i}:0.at` })),
  }),
  step: (s, { inputs }) => ({
    ...s,
    title: last(inputs.title, s.title), gain: last(inputs.gain, s.gain), on: last(inputs.on, s.on), mode: last(inputs.mode, s.mode),
  }),
});

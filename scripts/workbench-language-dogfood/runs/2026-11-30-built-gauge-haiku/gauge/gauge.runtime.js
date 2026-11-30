import { defineRuntime } from "kit/define";
import { gauge } from "./gauge.grammar.js";

// Nothing moves on its own: the panel steps only when a reading or a limit arrives.
export const gaugeRuntime = defineRuntime(gauge, {
  clock: () => ({ demand: true }),
  init: (record) => ({
    dials: Object.keys(record.dial).map((name) => {
      const dial = record.dial[name];
      return { name, min: dial.min, max: dial.max, limit: dial.limit, reading: null, over: false };
    }),
  }),
  step(state, { inputs, events }) {
    const dials = state.dials.map((d) => {
      let limit = d.limit;
      for (const change of inputs.limit) {
        if (change.key === d.name) limit = change.value;
      }
      const reading = inputs.reading[d.name];
      const over = reading > limit;
      if (over && !d.over) events.passed.push({ dial: d.name, value: reading });
      return { ...d, limit, reading, over };
    });
    return { dials };
  },
  events: { in: { limit: 8 }, out: { passed: 16 } },
});

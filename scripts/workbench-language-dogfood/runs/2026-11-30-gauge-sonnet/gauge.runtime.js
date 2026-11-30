import { defineRuntime } from "kit/define";
import { gauge } from "./gauge.grammar.js";

const fresh = (name, d) => ({
  name, min: d.min, max: d.max, declared: d.limit, limit: d.limit,
  value: 0, seen: false, over: false,
});

export const gaugeRuntime = defineRuntime(gauge, {
  clock: () => ({ demand: true }),
  init: (record) => ({ dials: Object.entries(record.dial).map(([name, d]) => fresh(name, d)) }),
  step(state, { record, inputs, events }) {
    const dials = Object.entries(record.dial).map(([name, d]) => {
      const old = state.dials.find((one) => one.name === name) ?? fresh(name, d);
      // A limit rewritten in the Program replaces one a person played.
      let limit = old.declared === d.limit ? old.limit : d.limit;
      let { value, seen } = old;
      for (const change of inputs.limit) if (change.key === name) limit = change.value;
      for (const sent of inputs.reading[name]) {
        value = sent.value;
        seen = true;
      }
      const over = seen && value > limit;
      if (over && !old.over) events.passed[name].push({ value, limit });
      return { name, min: d.min, max: d.max, declared: d.limit, limit, value, seen, over };
    });
    return { dials };
  },
  events: { in: { reading: 1, limit: 8 }, out: { passed: 1 } },
});

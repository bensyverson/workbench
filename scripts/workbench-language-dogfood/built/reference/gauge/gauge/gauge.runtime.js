import { defineRuntime } from "kit/define";
import { gauge } from "./gauge.grammar.js";

const dialsOf = (record) => Object.entries(record.dial ?? {}).map(([name, d], i) => ({ name, value: d.min, limit: d.limit, x: 50 + i * 100 }));
const last = (records, was) => (records.length ? records[records.length - 1].value : was);

export const gaugeRuntime = defineRuntime(gauge, {
  clock: () => ({ demand: true }),
  events: { in: { reading: 8, limit: 8 }, out: { passed: 8 } },
  init: (record) => ({ dials: dialsOf(record) }),
  step: (s, { inputs, events }) => ({
    dials: s.dials.map((d) => {
      const limit = last(inputs.limit.filter((r) => r.key === d.name), d.limit);
      let value = d.value;
      for (const r of inputs.reading[d.name]) {
        if (r.value > limit && value <= limit) events.passed[d.name].push({ value: r.value });
        value = r.value;
      }
      return { ...d, value, limit };
    }),
  }),
});

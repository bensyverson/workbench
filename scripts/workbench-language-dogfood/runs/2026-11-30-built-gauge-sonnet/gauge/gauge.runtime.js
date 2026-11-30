import { defineRuntime } from "kit/define";
import { gauge } from "./gauge.grammar.js";

const fresh = (name, d) => ({ name, min: d.min, max: d.max, limit: d.limit, chosen: null, value: null, level: null, over: false });
const hold = (x, d) => Math.min(d.max, Math.max(d.min, x));

export const gaugeRuntime = defineRuntime(gauge, {
  clock: () => ({ demand: true }),
  init: (record) => ({ dials: Object.entries(record.dial).map(([name, d]) => fresh(name, d)) }),
  step(state, { record, inputs, events }) {
    const dials = Object.entries(record.dial).map(([name, declared]) => {
      const old = state.dials.find((d) => d.name === name) ?? fresh(name, declared);
      const d = { ...old, min: declared.min, max: declared.max };
      d.limit = d.chosen === null ? declared.limit : hold(d.chosen, d);

      // Push once each time the dial becomes over its limit.
      const judge = () => {
        const over = d.value !== null && d.value > d.limit;
        if (over && !d.over) events.passed[name].push({ value: d.value, limit: d.limit });
        d.over = over;
      };
      judge();   // a rebuild may have moved the declared limit

      if (inputs.$rev.level[name] != null && inputs.level[name] !== d.level) {
        d.level = inputs.level[name];
        d.value = d.level;
        judge();
      }

      // Limits and readings in the order they were sent; a limit first at one instant.
      const arrived = [
        ...inputs.limit.filter((r) => r.key === name).map((r) => ({ T: r.$T, limit: r.value })),
        ...inputs.reading[name].map((r) => ({ T: r.$T, value: r.value })),
      ].sort((a, b) => a.T - b.T);
      for (const a of arrived) {
        if ("limit" in a) {
          d.chosen = hold(a.limit, d);
          d.limit = d.chosen;
        } else d.value = a.value;
        judge();
      }
      return d;
    });
    return { dials };
  },
  events: { in: { reading: 16, limit: 16 }, out: { passed: 16 } },
});

import { defineRuntime } from "kit/define";
import { gauge } from "./gauge.grammar.js";

// Nothing moves on its own: the panel steps only when a reading or a limit arrives.
export const gaugeRuntime = defineRuntime(gauge, {
  clock: () => ({ demand: true }),

  init: (record) => {
    const dials = {};
    for (const n of Object.keys(record.dial ?? {})) {
      const d = record.dial[n];
      dials[n] = { min: d.min, max: d.max, limit: d.limit, value: null, over: false };
    }
    return { dials };
  },

  step(state, { inputs, events }) {
    const dials = {};
    for (const n of Object.keys(state.dials)) dials[n] = { ...state.dials[n] };

    for (const n of Object.keys(dials)) {
      for (const r of inputs.reading[n]) dials[n].value = r.value;
    }
    for (const r of inputs.setLimit) {
      if (Object.hasOwn(dials, r.key)) dials[r.key].limit = r.value;
    }

    // Compare once per step, after every input, so each dial pushes at most one record.
    for (const n of Object.keys(dials)) {
      const d = dials[n];
      const over = d.value != null && d.value > d.limit;
      if (over !== state.dials[n].over) events.passed[n].push({ value: d.value, over });
      d.over = over;
    }

    return { ...state, dials };
  },

  events: { in: { reading: 1, setLimit: 8 }, out: { passed: 1 } },
});

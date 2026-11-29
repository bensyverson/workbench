import { defineRuntime } from "kit/define";
import { orbits } from "./lang.grammar.js";

// One beat is one second. An angle is in degrees, 0 at the top, turning clockwise.
// A marker passes the top at first + k * period for k = 0, 1, 2, ...
// The state is kept by nothing: each step counts the passes in (T - dt, T].
export const orbitsRuntime = defineRuntime(orbits, {
  clock: () => ({ tick: 0.01 }),
  init: () => ({}),
  step(state, { T, dt, record, events }) {
    for (const [, args] of Object.entries(record.marker ?? {})) {
      const [orbitName, angle, h, values] = args;
      const { period } = record.orbit[orbitName];
      const first = (((360 - angle) % 360) / 360) * period;
      const passes = (t) => (t < first ? 0 : Math.floor((t - first) / period) + 1);
      const count = passes(T) - passes(T - dt);
      for (let i = 0; i < count; i++) {
        events.plays[`${h.part}.${h.name}`].push({ ...values });
      }
    }
    return { ...state };
  },
  events: { in: {}, out: { plays: 64 } },
});

import { defineRuntime } from "kit/define";
import { orbits, MARKERS_PER_INPUT } from "./lang.grammar.js";

const TICK = 0.01; // seconds

// How many times a marker first at the top on beat `first` has passed it before beat `end`.
const passes = (end, first, period) => Math.max(0, Math.ceil((end - first) / period));

export const orbitsRuntime = defineRuntime(orbits, {
  clock: () => ({ tick: TICK }),
  init: () => ({ steps: 0, beat: 0 }),
  step(state, { record, events }) {
    // This step covers the beats [from, to). Counted from the step number, so nothing drifts.
    const from = (state.steps * TICK * record.tempo) / 60;
    const to = ((state.steps + 1) * TICK * record.tempo) / 60;

    for (const [orbit, angle, target, values = {}] of record.marker) {
      const period = record.orbit[orbit].beats;
      const first = (period * angle) / 360;
      const count = passes(to, first, period) - passes(from, first, period);
      for (let i = 0; i < count; i++) {
        events.play[`${target.part}.${target.name}`].push({ ...values });
      }
    }

    return { steps: state.steps + 1, beat: to };
  },
  // Per member, per step. With beats >= 0.25 and tempo <= 300 a marker passes at most once a step.
  events: { out: { play: MARKERS_PER_INPUT } },
});

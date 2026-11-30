import { defineRuntime } from "kit/define";
import { orbit } from "./orbit.grammar.js";

// Seconds per beat: a choice of this package, not something the kit sets.
const BEAT = 0.5;

// A marker at `angle` (degrees, clockwise from the top) reaches the top after
// tau seconds, then every period P. The step plays each crossing in (at, T].
export const orbitRuntime = defineRuntime(orbit, {
  clock: () => ({ tick: 1 / 8 }),
  events: { out: { plays: 8 } },
  init: () => ({ at: -1, plays: 0 }),
  step(state, { T, record, events }) {
    let count = 0;
    for (const [ring, angle, h, values] of record.marker ?? []) {
      const P = record.orbit[ring].period * BEAT;
      const tau = (((360 - angle) % 360) / 360) * P;
      const key = `${h.part}.${h.name}`;
      for (let k = Math.max(0, Math.floor((state.at - tau) / P)); tau + k * P <= T; k++) {
        if (tau + k * P > state.at) {
          events.plays[key].push(values);
          count++;
        }
      }
    }
    return { at: T, plays: state.plays + count };
  },
});

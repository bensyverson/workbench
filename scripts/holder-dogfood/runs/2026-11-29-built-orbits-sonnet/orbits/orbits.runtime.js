import { defineRuntime } from "kit/define";
import { orbits } from "./orbits.grammar.js";

const BEAT = 0.5; // seconds
const EPS = 1e-9;

// How many times a marker first at `first`, then every `period`, has passed the top by time t.
const passes = (t, first, period) => (t < first - EPS ? 0 : Math.floor((t - first) / period + EPS) + 1);

export const orbitsRuntime = defineRuntime(orbits, {
  clock: () => ({ tick: 1 / 8 }),
  events: { out: { play: 8 } },
  init: () => ({ until: -1, played: 0 }),
  step: (s, { T, record, events }) => {
    let played = s.played;
    for (const [orbit, { at, play, values }] of record.marker) {
      const period = record.orbit[orbit].beats * BEAT;
      const first = (at / 360) * period;
      const member = play.member === undefined ? "" : `.${play.member}`;
      for (let n = passes(T, first, period) - passes(s.until, first, period); n > 0; n--) {
        events.play[`${play.part}.${play.name}${member}`].push({ ...values });
        played++;
      }
    }
    return { until: T, played };
  },
});

import { defineRuntime } from "kit/define";
import { loops } from "./loops.grammar.js";

// Four beats a second. A mark plays on the first beat of each turn of its ring.
export const loopsRuntime = defineRuntime(loops, {
  clock: () => ({ tick: 1 / 4 }),
  events: { out: { sends: 8 } },
  init: () => ({ beat: 0, played: 0 }),
  step: (s, { record, events }) => {
    let played = s.played;
    for (const [ring, h, values] of record.mark ?? []) {
      if (s.beat % record.ring[ring].beats !== 0) continue;
      events.sends[`${h.part}.${h.name}`].push({ ...values });
      played += 1;
    }
    return { beat: s.beat + 1, played };
  },
});

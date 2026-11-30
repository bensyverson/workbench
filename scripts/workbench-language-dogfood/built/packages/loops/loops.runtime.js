import { defineRuntime } from "kit/define";
import { loops } from "./loops.grammar.js";

// Four beats a second. A mark plays on its own beat of each turn of its ring.
const marksOf = (record) => (record.mark ?? []).map(([, , , place], i) => ({ at: place.at, row: i, target: `arg.${record.name}.mark#${i}:3.at` }));

export const loopsRuntime = defineRuntime(loops, {
  clock: () => ({ tick: 1 / 4 }),
  events: { out: { sends: 8 } },
  init: (record) => ({ beat: 0, played: 0, marks: marksOf(record) }),
  step: (s, { record, events }) => {
    let played = s.played;
    for (const [ring, h, values, place] of record.mark ?? []) {
      const { beats } = record.ring[ring];
      if (s.beat % beats !== place.at % beats) continue;
      events.sends[`${h.part}.${h.name}`].push({ ...values });
      played += 1;
    }
    return { beat: s.beat + 1, played, marks: marksOf(record) };
  },
});

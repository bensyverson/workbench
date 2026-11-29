import { defineRuntime } from "kit/define";
import { keys } from "./keys.grammar.js";

// Four beats a second; each beat plays the next step and sends it.
export const keysRuntime = defineRuntime(keys, {
  clock: () => ({ tick: 1 / 4 }),
  events: { out: { played: 1 } },
  init: (record) => ({ beat: 0, at: 0, steps: (record.step ?? []).slice(0, 16).map(([key, velocity]) => ({ key, velocity })) }),
  step: (s, { events }) => {
    if (s.steps.length === 0) return { ...s, beat: s.beat + 1 };
    const at = s.beat % s.steps.length;
    events.played.push({ key: s.steps[at].key, velocity: s.steps[at].velocity });
    return { ...s, beat: s.beat + 1, at };
  },
});

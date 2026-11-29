import { defineRuntime } from "kit/define";
import { mixer } from "./mixer.grammar.js";

export const mixerRuntime = defineRuntime(mixer, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { level: 8 } },
  init: () => ({ level: 1, mix: 0 }),
  step: (s, { inputs }) => {
    const level = inputs.level.length ? inputs.level[inputs.level.length - 1].value : s.level;
    return { level, mix: (inputs.a + inputs.b + inputs.c) * level };
  },
});

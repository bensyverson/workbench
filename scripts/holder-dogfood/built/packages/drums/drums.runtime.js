import { defineRuntime } from "kit/define";
import { drums } from "./drums.grammar.js";

export const drumsRuntime = defineRuntime(drums, {
  clock: () => ({ tick: 1 / 8 }),
  events: { in: { hit: 8 } },
  init: () => ({ hits: 0, audio: 0 }),
  step: (s, { inputs }) => ({ hits: s.hits + inputs.hit.length, audio: inputs.hit.length ? 1 : s.audio * 0.5 }),
});

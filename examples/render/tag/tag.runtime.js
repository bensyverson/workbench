import { defineRuntime } from "kit/define";
import { tag } from "./tag.grammar.js";

// Ten steps a second; each keeps the number its input holds.
export const tagRuntime = defineRuntime(tag, {
  clock: () => ({ tick: 1 / 10 }),
  init: () => ({ n: 0 }),
  step: (s, { inputs }) => ({ n: inputs.n }),
});

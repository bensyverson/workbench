import { defineRuntime } from "kit/define";
import { badge } from "./badge.grammar.js";

// Ten beats a second; each step keeps the number its input holds.
export const badgeRuntime = defineRuntime(badge, {
  clock: () => ({ tick: 1 / 10 }),
  init: () => ({ n: 0, beats: 0 }),
  step: (s, { inputs }) => ({ n: inputs.n, beats: s.beats + 1 }),
});

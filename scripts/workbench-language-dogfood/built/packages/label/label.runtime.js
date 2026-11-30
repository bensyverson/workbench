import { defineRuntime } from "kit/define";
import { label } from "./label.grammar.js";

const stateOf = (record) => ({ shown: 1, words: record.words, source: record.source ?? "" });

export const labelRuntime = defineRuntime(label, {
  clock: () => ({ demand: true }),
  init: stateOf,
  step: (s, { record }) => stateOf(record),
});

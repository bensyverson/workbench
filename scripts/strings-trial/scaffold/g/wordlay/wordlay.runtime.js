// @ts-nocheck
import { defineRuntime } from "kit/define";
import { wordlay } from "./wordlay.grammar.js";
import { DEFAULT_TEXT } from "./defaults.js";

// Trusted runtime code: it hands the text and the advance table to the Program's `layout` lambda and keeps the answer.
// It does not read the text itself (rule R1 of rules.md).
const answer = (text, kernels, files) => {
  const r = kernels.layout(text, files.advances.advances, files.advances.fallback);
  return { text, count: r.words.length, total: r.total, words: r.words };
};

export const wordRuntime = defineRuntime(wordlay, {
  clock: () => ({ demand: true }),
  init: (record, { kernels, files }) => answer(DEFAULT_TEXT, kernels, files),
  step(state, { inputs, kernels, files }) {
    const last = inputs.text.length ? inputs.text[inputs.text.length - 1].value : state.text;
    return last === state.text ? state : answer(last, kernels, files);
  },
  events: { in: { text: 8 }, out: {} },
});

// @ts-nocheck
import { defineRuntime } from "kit/define";
import { exprlang } from "./exprlang.grammar.js";
import { DEFAULT_SOURCE } from "./defaults.js";

// Trusted runtime code: it hands the source to the Program's `run` lambda and keeps the answer. It does not read the
// text itself (rule R1 of rules.md).
const answer = (source, kernels) => {
  const r = kernels.run(source);
  return { source, parsed: r.parsed, ok: r.ok, value: r.value, errorLine: r.line, errorColumn: r.column, message: r.message };
};

export const exprRuntime = defineRuntime(exprlang, {
  clock: () => ({ demand: true }),
  init: (record, { kernels }) => answer(DEFAULT_SOURCE, kernels),
  step(state, { inputs, kernels }) {
    const last = inputs.source.length ? inputs.source[inputs.source.length - 1].value : state.source;
    return last === state.source ? state : answer(last, kernels);
  },
  events: { in: { source: 8 }, out: {} },
});

import { defineRuntime } from "kit/define";
import { langplay } from "./langplay.grammar.js";
import { START_SOURCE, START_GRAMMAR } from "./defaults.js";
import { analyze } from "./analyze.js";

const lastValue = (records, then) => (records.length ? records[records.length - 1].value : then);

export const langplayRuntime = defineRuntime(langplay, {
  clock: () => ({ demand: true }),
  init: () => analyze(START_SOURCE, START_GRAMMAR),
  step(state, { inputs }) {
    const source = lastValue(inputs.source, state.source);
    const grammar = lastValue(inputs.grammar, state.grammar);
    if (source === state.source && grammar === state.grammar) return state;
    return analyze(source, grammar);
  },
  events: { in: { source: 8, grammar: 8 } },
});

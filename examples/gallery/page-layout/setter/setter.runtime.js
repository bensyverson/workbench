import { defineRuntime } from "kit/define";
import { setter, MAX_TEXT } from "./setter.grammar.js";
import { setText } from "./layout.js";

function laid(state, metrics, live) {
  // The record keeps each param's written value; the value in force is the one lambdas read as $.
  const settings = { ...live };
  const key = JSON.stringify([state.text, metrics, settings]);
  if (key === state.key) return state;
  return { source: state.source, text: state.text, key, ...setText(state.text, metrics, settings) };
}

export const setterRuntime = defineRuntime(setter, {
  clock: () => ({ frame: true }),
  // init is handed no inputs, so nothing is set until the first step.
  init: (record) => ({ source: record.text, text: record.text, key: "", family: "", leadPt: 0, ascentPt: 0, words: [], pages: 0, lines: 0, perPage: 0, broken: 0, loosest: 1, ragged: 0 }),
  step(state, { record, inputs, globals }) {
    let { source, text } = state;
    if (record.text !== source) {
      source = record.text;
      text = record.text;
    }
    for (const r of inputs.write) text = [...r.value].slice(0, MAX_TEXT).join("");
    return laid({ ...state, source, text }, inputs.metrics, globals.$);
  },
  events: { in: { write: 256 }, out: {} },
});

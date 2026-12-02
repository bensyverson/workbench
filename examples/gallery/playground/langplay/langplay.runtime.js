import { defineRuntime } from "kit/define";
import { langplay } from "./langplay.grammar.js";
import { analyze } from "./analyze.js";
import { DEPTH_MAX, exampleOf, languagesOf } from "./starters.js";

// What the person controls; analyze() turns it into everything the views show.
const settingsOf = (s) => ({
  language: s.language, example: s.example, samples: s.samples, source: s.source, grammar: s.grammar,
  depth: s.depth, simplify: s.simplify, selected: s.selected,
});

// Replacing the text, the grammar or the language clears the selection: node ids belong to one tree.
const APPLY = {
  pick: (s, r, files) => {
    const loaded = exampleOf(files, r.language, r.example);
    return loaded === null ? s : { ...s, ...loaded, selected: -1 };
  },
  source: (s, r) => (r.value === s.source ? s : { ...s, source: r.value, selected: -1 }),
  grammar: (s, r) => (r.value === s.grammar ? s : { ...s, grammar: r.value, selected: -1 }),
  select: (s, r) => ({ ...s, selected: r.node }),
  depth: (s, r) => ({ ...s, depth: Math.min(DEPTH_MAX, Math.max(1, Math.round(r.value))) }),
  simplify: (s, r) => ({ ...s, simplify: r.value }),
};

export const langplayRuntime = defineRuntime(langplay, {
  clock: () => ({ demand: true }),
  init(record, { files }) {
    const first = exampleOf(files, "calc", 0);
    const settings = { ...first, depth: DEPTH_MAX, simplify: true, selected: -1 };
    return { languages: languagesOf(files), ...settings, ...analyze(settings) };
  },
  step(state, { inputs, files }) {
    // Every record of this step, in the order its sender sent it: a pick and an edit in one step must
    // not be reordered by which input they came through.
    const events = [];
    for (const name of Object.keys(APPLY)) for (const r of inputs[name]) events.push({ name, r, t: r.$T ?? 0 });
    if (events.length === 0) return state;
    events.sort((a, b) => a.t - b.t);
    let s = settingsOf(state);
    for (const e of events) s = APPLY[e.name](s, e.r, files);
    return { ...state, ...s, ...analyze(s) };
  },
  events: { in: { source: 8, grammar: 8, pick: 4, select: 8, depth: 8, simplify: 4 } },
});

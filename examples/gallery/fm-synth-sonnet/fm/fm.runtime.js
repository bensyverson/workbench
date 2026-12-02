import { defineRuntime } from "kit/define";
import { fm } from "./fm.grammar.js";

const CAP = 16;   // the state list's declared maximum

export const fmRuntime = defineRuntime(fm, {
  // Nothing animates here and no sample is state: the run steps when a note arrives.
  clock: () => ({ demand: true }),
  init(record) {
    const ops = Object.keys(record.ops).map((name) => {
      const [shape, env] = record.ops[name];
      return { name, ratio: shape.ratio, level: shape.level, feedback: shape.feedback, heard: record.heard.includes(name), env };
    });
    const envs = Object.keys(record.envs).map((name) => ({ name, ...record.envs[name] }));
    const mods = record.mod.map(([from, to]) => ({ from, to }));
    return { count: 0, voices: [], ops, envs, mods, phrase: record.phrase.map((n) => ({ ...n })) };
  },
  step(state, { inputs, params }) {
    const cap = Math.min(CAP, params.voices);
    let voices = [...state.voices];
    let count = state.count;
    for (const r of inputs.note) {
      if (r.on) {
        while (voices.length >= cap) voices.shift();   // steal the oldest
        voices.push({ note: r.note, velocity: r.velocity, held: true, age: count });
        count += 1;
      } else {
        const i = voices.findIndex((v) => v.held && v.note === r.note);
        if (i >= 0) voices = voices.map((v, j) => (j === i ? { ...v, held: false } : v));
      }
    }
    while (voices.length > cap) voices.shift();
    return { ...state, count, voices };
  },
  events: { in: { note: 32 } },
});

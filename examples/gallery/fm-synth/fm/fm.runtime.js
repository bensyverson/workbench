import { defineRuntime } from "kit/define";
import { fm } from "./fm.grammar.js";
import { KEYS_FIRST } from "./pitch.js";

const CAP = 16;   // the state list's declared maximum

export const fmRuntime = defineRuntime(fm, {
  // Nothing animates and no sample is state: the run steps when a key arrives.
  clock: () => ({ demand: true }),
  init(record) {
    const ops = Object.keys(record.ops).map((name) => {
      const [shape, env] = record.ops[name];
      return { name, ...shape, heard: record.heard.includes(name), env };
    });
    const envs = Object.keys(record.envs).map((name) => ({ name, ...record.envs[name] }));
    const mods = record.mod.map(([from, to, amount]) => ({ from, to, amount }));
    return { name: record.name, settings: { ...record.settings }, count: 0, voices: [], ops, envs, mods, phrase: record.phrase.map((n) => ({ ...n })) };
  },
  step(state, { inputs, record }) {
    const cap = Math.min(CAP, record.settings.voices);
    let voices = [...state.voices];
    let count = state.count;
    for (const r of inputs.key) {
      const note = KEYS_FIRST + r.index;
      if (r.on) {
        while (voices.length >= cap) voices.shift();   // steal the oldest
        voices.push({ note, velocity: r.velocity, held: true, age: count });
        count += 1;
      } else {
        const i = voices.findIndex((v) => v.held && v.note === note);
        if (i >= 0) voices = voices.map((v, j) => (j === i ? { ...v, held: false } : v));
      }
    }
    while (voices.length > cap) voices.shift();
    return { ...state, count, voices };
  },
  events: { in: { key: 32 } },
});

import { defineRuntime } from "kit/define";
import { transport } from "./transport.grammar.js";

const beatOf = (record, elapsed) => (elapsed + record.bar.at) % record.bar.beats;

export const transportRuntime = defineRuntime(transport, {
  clock: () => ({ tick: 1 / 16 }),
  events: { in: { tempo: 16 } },
  init: (record) => ({ beat: beatOf(record, 0), tempo: 120, elapsed: 0, target: `arg.${record.name}.bar:0.at` }),
  step: (s, { record, inputs }) => {
    const tempo = inputs.tempo.length ? inputs.tempo[inputs.tempo.length - 1].value : s.tempo;
    const elapsed = s.elapsed + s.tempo / 960;
    return { beat: beatOf(record, elapsed), tempo, elapsed, target: s.target };
  },
});

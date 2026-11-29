import { defineRuntime } from "kit/define";
import { lens } from "./lensbench.grammar.js";
import { bench } from "./bench.js";

// The last record a Control sent, or the setting held now.
const latest = (records, held) => (records.length > 0 ? records[records.length - 1].value : held);

export const lensbenchRuntime = defineRuntime(lens, {
  clock: () => ({ demand: true }),
  init: (record) => bench(record, record.field, record.aperture),
  step: (state, { record, inputs }) => bench(record, latest(inputs.field, state.field), latest(inputs.fnumber, state.fnumber)),
  events: { in: { field: 1, fnumber: 1 }, out: {} },
});

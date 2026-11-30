import { defineRuntime } from "kit/define";
import { chart } from "./chart.grammar.js";

const stateOf = (record) => ({
  shown: record.bars.length,
  bars: record.bars.map((value, i) => ({ x: ((i + 0.5) * 320) / record.bars.length, value, target: `arg.${record.name}.bars:0[${i}]` })),
});

export const chartRuntime = defineRuntime(chart, {
  clock: () => ({ demand: true }),
  init: stateOf,
  step: (s, { record }) => stateOf(record),
});

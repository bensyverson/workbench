import { defineRuntime } from "kit/define";
import { lens } from "./lens.grammar.js";
import { traceLens } from "./trace.js";

// A demand part: the state is a pure function of the Program and its params.
export const lensRuntime = defineRuntime(lens, {
  clock: () => ({ demand: true }),
  init: (record, ctx) => traceLens(record, ctx.params),
  step: (state, ctx) => traceLens(ctx.record, ctx.params),
  events: { in: {}, out: {} },
});

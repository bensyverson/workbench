import { defineGrammar, name, data, listOf } from "kit/define";
import { chartDialect } from "./chart.dialect.js";

// chart("<name>").bars([<number from 0 to 100>, …]), 1 to 32 of them
export const chart = defineGrammar(chartDialect, {
  root: "chart",
  constructs: { chart: { opens: [name()], slots: {
    bars: { kind: "decl", args: [data(listOf(data("number", { min: 0, max: 100 }), { min: 1 }))], once: true, required: true, check(call, ctx) {
      if (call.args[0].length > 32) ctx.error("C001", `a figure has at most 32 bars, not ${call.args[0].length}`, { arg: 0 });
    } },
  } } },
});

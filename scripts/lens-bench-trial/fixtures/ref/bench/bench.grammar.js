import { defineGrammar, name, data } from "kit/define";
import { benchDialect } from "./bench.dialect.js";

// A lens is named; it declares a sensor param, its surfaces from the object side (radius 0 is flat) and which surface is the stop.
export const bench = defineGrammar(benchDialect, {
  root: "bench",
  params: { slot: "param" },
  constructs: {
    bench: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        surface: { kind: "decl", args: [data({ radius: data("number", { min: -10000, max: 10000 }), thickness: "number", glass: "string", semi: "number" })] },
        stop: { kind: "decl", args: [data({ index: "number" })] },
      },
    },
  },
});

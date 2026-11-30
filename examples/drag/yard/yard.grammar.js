import { defineGrammar, name, data, listOf } from "kit/define";
import { yardDialect } from "./yard.dialect.js";

// A yard is named; each truck starts at a point.
export const yard = defineGrammar(yardDialect, {
  root: "yard",
  params: { slot: "param" },
  constructs: {
    yard: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        truck: { kind: "decl", args: [data({ at: data(listOf(data("number", { min: 0, max: 100 }))) })] },
      },
    },
  },
});

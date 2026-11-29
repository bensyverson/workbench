import { defineGrammar, name, data } from "kit/define";
import { tallyDialect } from "./tally.dialect.js";

// A tally is named and has a title; what it counts arrives over wires.
export const tally = defineGrammar(tallyDialect, {
  root: "tally",
  params: { slot: "param" },
  constructs: {
    tally: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        title: { kind: "decl", args: [data("string")], once: true, required: true },
      },
    },
  },
});

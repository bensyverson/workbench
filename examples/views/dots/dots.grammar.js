import { defineGrammar, name, data, listOf } from "kit/define";
import { dotsDialect } from "./dots.dialect.js";

// A field is named; it declares params and dots, each a radius (1 to 40) and a position on the field.
export const dots = defineGrammar(dotsDialect, {
  root: "dots",
  params: { slot: "param" },
  constructs: {
    dots: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        dot: { kind: "decl", args: [data({ r: data("number", { min: 1, max: 40 }), at: data(listOf(data("number", { min: 0, max: 200 }))) })] },
      },
    },
  },
});

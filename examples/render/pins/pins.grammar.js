import { defineGrammar, name, data, listOf } from "kit/define";
import { pinsDialect } from "./pins.dialect.js";

// A board is named; it declares params and pins, each a position on the board.
export const pins = defineGrammar(pinsDialect, {
  root: "pins",
  params: { slot: "param" },
  constructs: {
    pins: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        pin: { kind: "decl", args: [data({ at: data(listOf(data("number", { min: 0, max: 200 }))) })] },
      },
    },
  },
});

import { defineGrammar, name, data } from "kit/define";
import { rollDialect } from "./roll.dialect.js";

export const roll = defineGrammar(rollDialect, {
  root: "roll",
  constructs: {
    roll: {
      opens: [name()],
      slots: {
        note: { kind: "decl", args: [data({ row: data("number", { min: 0, max: 11, whole: true }), start: data("number", { min: 0, max: 63 }), length: data("number", { min: 1, max: 16 }) })] },
      },
    },
  },
});

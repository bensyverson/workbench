import { defineGrammar, name, data } from "kit/define";
import { shelfDialect } from "./shelf.dialect.js";

// A list is named; each book starts on a shelf.
export const shelf = defineGrammar(shelfDialect, {
  root: "shelf",
  params: { slot: "param" },
  constructs: {
    shelf: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        book: { kind: "decl", args: [data({ on: data("number", { min: 0, max: 2 }) })] },
      },
    },
  },
});

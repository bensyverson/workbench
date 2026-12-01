// @ts-nocheck
import { defineGrammar, name, lambda } from "kit/define";
import { wordDialect } from "./wordlay.dialect.js";

// A Program is a named layout with its `layout` lambda; `.fn("<name>", (<x>) => …)` adds a helper it may call.
export const wordlay = defineGrammar(wordDialect, {
  root: "wordlay",
  constructs: {
    wordlay: {
      opens: [name()],
      slots: {
        fn: { kind: "unit", unit: "fn" },
        layout: { kind: "decl", args: [lambda("layout")], once: true, required: true },
      },
    },
  },
});

// @ts-nocheck
import { defineGrammar, name, lambda } from "kit/define";
import { exprDialect } from "./exprlang.dialect.js";

// A Program is a named playground with its `run` lambda; `.fn("<name>", (<x>) => …)` adds a helper it may call.
export const exprlang = defineGrammar(exprDialect, {
  root: "exprlang",
  constructs: {
    exprlang: {
      opens: [name()],
      slots: {
        fn: { kind: "unit", unit: "fn" },
        run: { kind: "decl", args: [lambda("run")], once: true, required: true },
      },
    },
  },
});

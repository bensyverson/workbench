import { defineGrammar, name, data } from "kit/define";
import { keysDialect } from "./keys.dialect.js";

// keys("<name>").step(<key>, <velocity>)…: the steps, in the order they play; at most sixteen.
export const keys = defineGrammar(keysDialect, {
  root: "keys",
  constructs: { keys: { opens: [name()], slots: { step: { kind: "decl", args: [data("number", { min: 0, max: 127, whole: true }), data("number", { min: 0, max: 1 })] } } } },
});

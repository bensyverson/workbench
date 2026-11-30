import { defineGrammar, name, data } from "kit/define";
import { labelDialect } from "./label.dialect.js";

// label("<name>").words("<words>").source("<web address>"), the .source optional
export const label = defineGrammar(labelDialect, {
  root: "label",
  constructs: { label: { opens: [name()], slots: {
    words: { kind: "decl", args: [data("string")], once: true, required: true },
    source: { kind: "decl", args: [data("string")], once: true },
  } } },
});

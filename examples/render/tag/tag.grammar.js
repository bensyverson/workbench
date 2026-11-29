import { defineGrammar, name, data } from "kit/define";
import { tagDialect } from "./tag.dialect.js";

// A tag is named and declares params; what it shows arrives over a wire.
export const tag = defineGrammar(tagDialect, {
  root: "tag",
  params: { slot: "param" },
  constructs: {
    tag: {
      opens: [name()],
      slots: { param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" } },
    },
  },
});

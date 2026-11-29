import { defineGrammar, name, data } from "kit/define";
import { badgeDialect } from "./badge.dialect.js";

// A badge is named and declares params; what it shows arrives over a wire.
export const badge = defineGrammar(badgeDialect, {
  root: "badge",
  params: { slot: "param" },
  constructs: {
    badge: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
      },
    },
  },
});

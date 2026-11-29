import { defineGrammar, name, data } from "kit/define";
import { opticDialect } from "./optic.dialect.js";

// A lens is named; it lists its surfaces from the object side, each a radius (0 is flat), the thickness to the next
// surface, the glass after it (a glass code, or "air") and a semi-diameter.
export const optic = defineGrammar(opticDialect, {
  root: "optic",
  constructs: {
    optic: {
      opens: [name()],
      slots: {
        surface: { kind: "decl", args: [data({ radius: data("number", { min: -10000, max: 10000 }), thickness: "number", glass: "string", semi: "number" })] },
      },
    },
  },
});

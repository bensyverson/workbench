import { defineGrammar, name, data } from "kit/define";
import { lens as lensDialect } from "./lens.dialect.js";

// How a lens is written. A Program is one lens: .param(...) declares a param
// the runtime reads; .surface({...}) adds one surface, object side first.
// The surface slot is declared first so its call numbers (surface#k) start at 0. A
// surface with a radius is curved (positive: its center is on the image side);
// one without is flat. The aperture stop is a flat surface with stop: true.

export const lens = defineGrammar(lensDialect, {
  root: "lens",
  params: { slot: "param" },
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        surface: {
          kind: "decl",
          args: [data({
            "radius?": data("number", { min: -5000, max: 5000 }),
            "thickness?": data("number", { min: 0, max: 500 }),
            glass: "string",
            size: data("number", { min: 0, max: 200 }),
            "stop?": "boolean",
          })],
        },
        param: {
          kind: "decl",
          args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })],
          as: "params",
        },
      },
    },
  },
});

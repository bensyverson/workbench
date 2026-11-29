import { defineGrammar, name, data } from "kit/define";
import { lensDialect } from "./lens.dialect.js";

// lens("<name>")
//   .param("<name>", { value, min, max })       a parameter the view and the Controls set (field angle, f-number)
//   .film({ half })                              the imaging area: half its height, in mm
//   .surface({ radius, thickness, glass, semi, stop })   one surface, in order from the object side
export const lens = defineGrammar(lensDialect, {
  root: "lens",
  params: { slot: "param" },
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        param: {
          kind: "decl",
          args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })],
          as: "params",
        },
        film: {
          kind: "decl",
          args: [data({ half: data("number", { min: 0 }) })],
          once: true,
          required: true,
        },
        surface: {
          kind: "decl",
          args: [
            data({
              radius: "number",
              "thickness?": data("number", { min: 0 }),
              glass: "string",
              semi: data("number", { min: 0 }),
              "stop?": "boolean",
            }),
          ],
        },
      },
    },
  },
});

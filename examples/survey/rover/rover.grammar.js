import { defineGrammar, name, data, listOf } from "kit/define";
import { roverDialect } from "./rover.dialect.js";

// A rover is named. It declares the field it drives on, in meters, and where it starts.
export const rover = defineGrammar(roverDialect, {
  root: "rover",
  params: { slot: "param" },
  constructs: {
    rover: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        field: { kind: "decl", args: [data({ width: data("number", { min: 20, max: 1000 }), height: data("number", { min: 20, max: 1000 }) })], once: true, required: true },
        start: { kind: "decl", args: [data({ at: data(listOf(data("number", { min: 0, max: 1000 }))) })], once: true, required: true },
      },
    },
  },
});

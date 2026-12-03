import { defineGrammar, name, ref, data, lambda } from "kit/define";
import { glueDialect } from "./glue.dialect.js";

export const glue = defineGrammar(glueDialect, {
  root: "glue",
  params: { slot: "param" },
  constructs: {
    glue: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        label: { kind: "decl", args: [data("string")], once: true },
        memory: { kind: "decl", args: [name("memory"), data("number")] },
        value: { kind: "decl", args: [name("values")], as: "values" },
        event: { kind: "decl", args: [name("events"), ref("memory"), lambda("on")], as: "events" },
        give: { kind: "decl", args: [lambda("give")], once: true, required: true },
      },
    },
  },
});

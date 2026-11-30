import { defineGrammar, name, data } from "kit/define";
import { transportDialect } from "./transport.dialect.js";

// transport("<name>").bar({ beats: <n>, at: <beat the playhead starts on> })
export const transport = defineGrammar(transportDialect, {
  root: "transport",
  constructs: { transport: { opens: [name()], slots: {
    bar: { kind: "decl", args: [data({ beats: data("number", { min: 1, max: 64, whole: true }), at: data("number", { min: 0, max: 64 }) })], once: true, required: true },
  } } },
});

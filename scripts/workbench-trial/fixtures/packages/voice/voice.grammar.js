import { defineGrammar, name, data } from "kit/define";
import { voiceDialect } from "./voice.dialect.js";

// voice("<name>").param("cutoff", { value, min, max }): a voice and its filter cutoff, in hertz.
export const voice = defineGrammar(voiceDialect, {
  root: "voice",
  params: { slot: "param" },
  constructs: { voice: { opens: [name()], slots: { param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" } } } },
});

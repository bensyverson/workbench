// @ts-nocheck
import { defineGrammar, name, data, enumOf } from "kit/define";
import { groteskDialect } from "./grotesk.dialect.js";

// A face has its proportions; each glyph is built from stems, bowls and arches. Every number is a literal at its call,
// so a Grip can write it back.
export const grotesk = defineGrammar(groteskDialect, {
  root: "face",
  params: { slot: "param" },
  constructs: {
    face: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        word: { kind: "decl", args: [data("string")], once: true },
        metrics: {
          kind: "decl", once: true, required: true,
          args: [data({
            xHeight: data("number", { min: 300, max: 700 }),
            capHeight: data("number", { min: 500, max: 900 }),
            stem: data("number", { min: 40, max: 200 }),
            contrast: data("number", { min: 0, max: 0.6 }),
            roundness: data("number", { min: 0.3, max: 1 }),
          })],
        },
      },
    },
    glyph: {
      parent: "face",
      required: true,
      opens: [name()],
      record: "calls",
      slots: {
        stem: { kind: "decl", args: [data({ x: "number", "edge?": enumOf(["left", "right"]), height: enumOf(["x", "cap"]) })] },
        bowl: { kind: "decl", args: [data({ x: "number", width: "number", height: enumOf(["x", "cap"]) })] },
        arch: { kind: "decl", args: [data({ x: "number", width: "number" })] },
        advance: { kind: "decl", args: [data("number", { min: 100, max: 1200 })], once: true },
      },
    },
  },
});

import { defineGrammar, data, name } from "kit/define";
import { grotesk } from "./grotesk.dialect.js";

const n = (min, max) => data("number", { min, max });

export const face = defineGrammar(grotesk, {
  root: "face",
  constructs: {
    face: {
      opens: [name()],
      slots: {
        stemWidth: { kind: "decl", args: [n(30, 140)], once: true, required: true },
        contrast: { kind: "decl", args: [n(0, 0.6)], once: true, required: true },
        roundness: { kind: "decl", args: [n(0.2, 0.9)], once: true, required: true },
        xHeight: { kind: "decl", args: [n(300, 700)], once: true, required: true },
        capHeight: { kind: "decl", args: [n(400, 900)], once: true, required: true },
        ascender: { kind: "decl", args: [n(400, 950)], once: true, required: true },
        descender: { kind: "decl", args: [n(-400, 0)], once: true, required: true },
      },
    },
    glyph: {
      parent: "face",
      required: true,
      opens: [name()],
      record: "calls",
      slots: {
        advance: { kind: "decl", args: [n(100, 1000)], once: true },
        stem: { kind: "decl", args: [n(-200, 1000), n(-300, 1000), n(-300, 1000)] },
        barUp: { kind: "decl", args: [n(-200, 1000), n(-200, 1000), n(-300, 1000)] },
        barDown: { kind: "decl", args: [n(-200, 1000), n(-200, 1000), n(-300, 1000)] },
        bowl: { kind: "decl", args: [n(-200, 1000), n(-200, 1000), n(-300, 1000), n(-300, 1000)] },
        arch: { kind: "decl", args: [n(-200, 1000), n(-200, 1000), n(-300, 1000), n(-300, 1000)] },
      },
    },
  },
});

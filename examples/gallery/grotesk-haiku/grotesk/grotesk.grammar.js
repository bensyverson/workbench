import { defineGrammar, name, data, enumOf } from "kit/define";
import { grotesk } from "./grotesk.dialect.js";

export const typeface = defineGrammar(grotesk, {
  root: "face",
  constructs: {
    face: {
      opens: [name()],
      slots: {
        proportions: {
          kind: "decl",
          args: [data({ stemWidth: "number", xHeight: "number", capHeight: "number", roundness: "number" })],
          once: true,
          required: true,
        },
      },
    },
    glyph: {
      parent: "face",
      required: true,
      opens: [name("glyph")],
      record: "calls",
      slots: {
        metrics: {
          kind: "decl",
          args: [data({ advance: "number", unicode: "number" })],
          once: true,
          required: true,
        },
        stem: {
          kind: "decl",
          args: [data({ from: enumOf(["left", "right"]), inset: "number", reach: enumOf(["xHeight", "capHeight"]) })],
        },
        bar: {
          kind: "decl",
          args: [data({ left: "number", right: "number", y: "number", thickness: "number" })],
        },
        ring: {
          kind: "decl",
          args: [data({ left: "number", right: "number", reach: enumOf(["xHeight", "capHeight"]), overshoot: "number" })],
        },
        arch: {
          kind: "decl",
          args: [data({ left: "number", right: "number", reach: enumOf(["xHeight", "capHeight"]) })],
        },
      },
    },
  },
});

// @ts-nocheck
import { defineDialect, exact, struct, list } from "kit/define";

// The scaffold's Dialect: one lambda slot, `layout`, in the CPU tier. It takes the text, the advance table (the advance
// of the character whose code is the index, for codes 0 to 127) and the advance of any other character, and returns
// the words laid out on one line. What the checker reads is the value outputs and the state's `words`: do not rename.
export const WORD = struct({ text: "str", start: "f64", width: "f64", x: "f64" });
export const LAYOUT = struct({ total: "f64", words: list(WORD, 2048) });

export const wordDialect = defineDialect({
  name: "wordlay",
  numberType: "f64",
  spaces: { page: { pure: true } },
  objects: { Params: { label: "the params ($)", members: {} }, Inputs: { label: "the inputs", members: {} } },
  globals: { $: "Params", inp: "Inputs" },
  inputs: { object: "Inputs", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {
    layout: { params: ["str", list("f64", 128), "f64"], returns: LAYOUT, space: "page", tier: "cpu" },
  },
  files: { advances: { kind: "json", path: "advances.json", note: "{ advances: [128 numbers], fallback: number }: the advance of each character by its code, and of any other" } },
  params: { object: "Params", name: "$" },
  environment: () => ({ objects: {} }),
  state: { text: "str", count: "f64", total: "f64", words: list(WORD, 2048) },
  text: (s) => `${s.count} words, ${s.total} wide`,
  ports: {
    in: {
      text: { seam: "Event<{ value: str }>", note: "the text, whole, each time it changes" },
    },
    out: {
      count: { seam: "f64", from: "count", note: "the number of words" },
      total: { seam: "f64", from: "total", note: "the width of the line: the last word's x plus its width, 0 with no words" },
    },
  },
});

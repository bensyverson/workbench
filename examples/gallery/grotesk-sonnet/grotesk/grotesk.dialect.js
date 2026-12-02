import { defineDialect, struct, list } from "kit/define";

export const grotesk = defineDialect({
  name: "grotesk",
  frames: {
    page: {
      dims: 2,
      note: "font units across the set word; x runs right from the first pen position, y runs DOWN (the font's y negated), baseline at 0",
      extent: (record) => ({ min: [-100, -1000], max: [4300, 250] }),
    },
  },
  ports: {
    in: {
      word: { seam: "Event<{ value: str }>", note: "the word typed into the page's text Control; the face is set in it" },
    },
  },
  state: {
    word: "str",
    stem: "f64",
    roundness: "f64",
    contrast: "f64",
    xHeight: "f64",
    capHeight: "f64",
    ascender: "f64",
    descender: "f64",
    width: "f64",
    stemGx: "f64",
    stemGy: "f64",
    roundGx: "f64",
    roundGy: "f64",
    contrastGx: "f64",
    contrastGy: "f64",
    set: list(struct({ ch: "str", x: "f64", d: "str" })),
    table: list(struct({ name: "str", advance: "f64", paths: "f64", nodes: "f64", curves: "f64", lines: "f64", left: "f64", right: "f64" })),
  },
  text(state) {
    return "grotesk: word \"" + state.word + "\", stem " + state.stem + ", " + state.set.length + " glyphs set, " + state.table.length + " glyphs in the face";
  },
});

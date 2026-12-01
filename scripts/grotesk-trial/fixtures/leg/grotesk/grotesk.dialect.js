// @ts-nocheck
import { defineDialect, exact, list, struct } from "kit/define";

// A typeface: glyphs built from components. The run's state holds each glyph's outline as path data in font units
// (y up), its advance and its node count, and the word a person typed.

export const groteskDialect = defineDialect({
  name: "grotesk",
  numberType: "f64",
  text: (s) => [`word "${s.word}"`, ...s.glyphs.map((g) => `${g.name}: advance ${g.advance}, ${g.nodes} nodes`)].join("\n"),
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment() { return { objects: { Params: { members: {} } } }; },
  state: {
    word: "str",
    stem: "f64", stemAt: "str",
    roundness: "f64", roundnessAt: "str",
    xHeight: "f64", capHeight: "f64",
    glyphs: list(struct({ name: "str", d: "str", advance: "f64", nodes: "f64", contours: "f64" }), 32),
  },
  frames: { em: { dims: 2, note: "font units, y down from the ascender line", extent: () => ({ min: [0, 0], max: [3600, 1000] }) } },
  ports: { in: { word: { seam: "Event<{ value: str }>", note: "the word set in the font" } }, out: {} },
});

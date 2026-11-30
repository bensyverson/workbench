// scripts/holder-dogfood/built/packages/face with a view added, and a clock that steps only on demand (the built one
// ticks, which a workbench with no clock refuses).
import { defineDialect, defineGrammar, defineRuntime, defineUI, exact, struct, name, data } from "kit/define";

export const dialect = defineDialect({
  name: "face",
  numberType: "f64",
  text: (s) => `unitsPerEm ${s.measures.unitsPerEm} ascent ${s.measures.ascent} xHeight ${s.measures.xHeight}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { measures: struct({ unitsPerEm: "f64", ascent: "f64", descent: "f64", xHeight: "f64" }) },
  ports: {
    out: { measures: { seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }", from: "measures", note: "the face's measurements, as it computes them" } },
  },
});

export const grammar = defineGrammar(dialect, {
  root: "face",
  constructs: { face: { opens: [name()], slots: {
    family: { kind: "decl", args: [data("string")], once: true, required: true },
    cut: { kind: "decl", args: [data({ weight: "number", slant: "boolean" })] },
  } } },
});

const measures = () => ({ unitsPerEm: 1000, ascent: 740, descent: 210, xHeight: 460 });

export const runtime = defineRuntime(grammar, { clock: () => ({ demand: true }), init: () => ({ measures: measures() }), step: (s) => s });

export const ui = defineUI(grammar, { views: { specimen: { render: "./specimen.render.js", label: "Specimen" } } });

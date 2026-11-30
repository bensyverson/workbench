import { defineDialect, defineGrammar, defineRuntime, defineUI, exact, name, data, program } from "kit/define";

const MEASURES = "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }";

export const dialect = defineDialect({
  name: "layout",
  numberType: "f64",
  text: (s) => `pages ${s.pages}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { pages: "f64" },
  inputs: { object: "In", name: "inp" },
  objects: { In: { label: "the inputs (inp)", members: {} } },
  globals: { inp: "In" },
  frames: { sheet: { dims: 2, note: "millimeters on one page, from its top left corner", extent: (record) => ({ min: [0, 0], max: [record.page.width, record.page.height] }) } },
  ports: { in: { metrics: { each: "face", seam: MEASURES, required: true, note: "the measurements of that face, which the lines are set by" } } },
});

export const grammar = defineGrammar(dialect, {
  root: "layout",
  constructs: { layout: { opens: [name()], slots: {
    face: { kind: "decl", args: [program("face", { dialect: "face" })] },
    page: { kind: "decl", args: [data({ width: "number", height: "number" })], once: true, required: true },
    text: { kind: "decl", args: [data({ role: "string", words: "string" })] },
  } } },
});

export const runtime = defineRuntime(grammar, { clock: () => ({ demand: true }), init: () => ({ pages: 1 }), step: (s) => s });

export const ui = defineUI(grammar, { views: { pages: { render: "./pages.render.js", frame: "sheet", label: "Pages" } } });

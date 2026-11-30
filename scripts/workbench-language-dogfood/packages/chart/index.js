import { defineDialect, defineGrammar, defineRuntime, defineUI, exact, name, data } from "kit/define";

export const dialect = defineDialect({
  name: "chart",
  numberType: "f64",
  text: (s) => `shown ${s.shown}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { shown: "f64" },
  frames: { plot: { dims: 2, note: "pixels from the figure's top left corner", extent: () => ({ min: [0, 0], max: [320, 200] }) } },
});

export const grammar = defineGrammar(dialect, {
  root: "chart",
  constructs: { chart: { opens: [name()], slots: { bars: { kind: "decl", args: [data("number[]")], once: true, required: true } } } },
});

export const runtime = defineRuntime(grammar, { clock: () => ({ demand: true }), init: () => ({ shown: 0 }), step: (s) => s });

export const ui = defineUI(grammar, { views: { figure: { render: "./figure.render.js", frame: "plot", label: "Figure" } } });

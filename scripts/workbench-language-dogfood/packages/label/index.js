import { defineDialect, defineGrammar, defineRuntime, defineUI, exact, name, data } from "kit/define";

export const dialect = defineDialect({
  name: "label",
  numberType: "f64",
  text: (s) => `shown ${s.shown}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { shown: "f64" },
  frames: { card: { dims: 2, note: "pixels from the caption's top left corner", extent: () => ({ min: [0, 0], max: [240, 32] }) } },
});

export const grammar = defineGrammar(dialect, {
  root: "label",
  constructs: { label: { opens: [name()], slots: {
    words: { kind: "decl", args: [data("string")], once: true, required: true },
    source: { kind: "decl", args: [data("string")], once: true },
  } } },
});

export const runtime = defineRuntime(grammar, { clock: () => ({ demand: true }), init: () => ({ shown: 0 }), step: (s) => s });

export const ui = defineUI(grammar, { views: { caption: { render: "./caption.render.js", frame: "card", label: "Caption" } } });

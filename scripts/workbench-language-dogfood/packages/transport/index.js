import { defineDialect, defineGrammar, defineRuntime, defineUI, exact, name, data } from "kit/define";

export const dialect = defineDialect({
  name: "transport",
  numberType: "f64",
  text: (s) => `beat ${s.beat} tempo ${s.tempo}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { beat: "f64", tempo: "f64" },
  frames: { bar: { dims: 2, note: "x in beats from the bar's first beat, y from 0 at the top to 1 at the bottom", extent: (record) => ({ min: [0, 0], max: [record.bar.beats, 1] }) } },
  ports: {
    in: { tempo: { seam: "Event<{ value: f64 }>", note: "a new tempo, in beats per minute" } },
    out: { beat: { seam: "f64", from: "beat", note: "the beat the playhead is on" } },
  },
});

export const grammar = defineGrammar(dialect, {
  root: "transport",
  constructs: { transport: { opens: [name()], slots: {
    bar: { kind: "decl", args: [data({ beats: "number" })], once: true, required: true },
  } } },
});

export const runtime = defineRuntime(grammar, {
  clock: () => ({ tick: 1 / 16 }),
  events: { in: { tempo: 16 } },
  init: () => ({ beat: 0, tempo: 120 }),
  step: (s, { inputs }) => ({ beat: s.beat + s.tempo / 960, tempo: inputs.tempo.length ? inputs.tempo[inputs.tempo.length - 1].value : s.tempo }),
});

export const ui = defineUI(grammar, {
  views: { playhead: { render: "./playhead.render.js", frame: "bar", label: "Playhead" } },
  controls: { tempo: { kind: "number", label: "Tempo", min: 40, max: 240, value: 120 } },
});

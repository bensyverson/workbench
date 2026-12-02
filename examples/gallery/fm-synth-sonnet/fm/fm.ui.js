import { defineUI, split } from "kit/define";
import { fm } from "./fm.grammar.js";

// One knob per operator parameter. `to` writes the release back into the Program's text.
const knobsFor = (field, min, max, step) => ({
  kind: "number", min, max, step, value: min, look: "knob",
  each: (record) => Object.keys(record.ops).map((op, i) => ({
    key: op, label: `${op} ${field}`, value: record.ops[op][0][field],
    to: `arg.${record.name}.op#${i}:1.${field}`,
  })),
});

export const fmUI = defineUI(fm, {
  views: {
    picture: { render: "./picture.js", label: "Sound" },
  },
  controls: {
    ratio: knobsFor("ratio", 0, 32, 0.5),
    level: knobsFor("level", 0, 8, 0.05),
    feedback: knobsFor("feedback", 0, 4, 0.05),
    rate: { kind: "number", label: "sample rate", min: 8000, max: 96000, step: 1000, value: 44100, to: "param.sampleRate" },
  },
  actions: { wav: { label: "Export .wav", module: "./wav.js", export: "exportWav", gives: "file" } },
  layout: split("column", [3, 1], "picture", "controls"),
});

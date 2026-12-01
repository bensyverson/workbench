// @ts-nocheck: a leg's files import the kit by bare name and are judged by the trial's checker, not by tsc.
import { defineUI, split } from "kit/define";
import { synth } from "./synth.grammar.js";

const KNOBS = { ratio: { min: 0.25, max: 8 }, level: { min: 0, max: 4 }, feedback: { min: 0, max: 2 } };

// One knob per operator field, each writing its literal back into the Program.
export const synthUI = defineUI(synth, {
  views: { sound: { render: "./view.js", label: "Sound", reads: {} } },
  layout: split("row", [3, 2], "sound", "controls"),
  controls: {
    knob: {
      kind: "number", min: 0, max: 1, value: 0, look: "knob", label: "Knob",
      each: (record) => Object.keys(record.operator).flatMap((name, index) => Object.keys(KNOBS).map((field) => ({
        key: `${name}.${field}`, label: `${name} ${field}`, value: record.operator[name][field], min: KNOBS[field].min, max: KNOBS[field].max,
        to: `arg.${record.name}.operator#${index}:1.${field}`,
      }))),
    },
  },
  actions: { exportWav: { label: "Export .wav", module: "./export.js", export: "exportWav", gives: "file" } },
});

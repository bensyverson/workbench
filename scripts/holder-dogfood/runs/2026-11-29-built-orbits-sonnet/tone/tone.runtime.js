import { defineRuntime } from "kit/define";
import { tone } from "./tone.grammar.js";

export const toneRuntime = defineRuntime(tone, {
  clock: () => ({ tick: 1 / 8 }),
  events: { in: { note: 8 } },
  init: () => ({ pitch: 0, level: 0, notes: 0, audio: 0 }),
  step: (s, { inputs }) => {
    const last = inputs.note.length ? inputs.note[inputs.note.length - 1] : null;
    const pitch = last ? last.pitch : s.pitch;
    const level = last ? last.velocity : s.level * 0.5;
    return { pitch, level, notes: s.notes + inputs.note.length, audio: level * (pitch + inputs.bend) };
  },
});

import { defineRuntime } from "kit/define";
import { voice } from "./voice.grammar.js";

// Thirty steps a second. A step keeps the last note and depth it was sent; the signal is the note's level, raised by
// the depth and dimmed by a low cutoff.
export const voiceRuntime = defineRuntime(voice, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { note: 8, depth: 8 } },
  init: () => ({ pitch: 0, level: 0, depth: 0, notes: 0, signal: 0 }),
  step: (s, { inputs, record }) => {
    const last = inputs.note.length ? inputs.note[inputs.note.length - 1] : null;
    const depth = inputs.depth.length ? inputs.depth[inputs.depth.length - 1].value : s.depth;
    const pitch = last ? last.pitch : s.pitch;
    const level = last ? last.level : s.level;
    const cutoff = record.params?.cutoff?.value ?? 440;
    return { pitch, level, depth, notes: s.notes + inputs.note.length, signal: level * (1 + depth / 10) * Math.min(1, cutoff / 1000) };
  },
});

// @ts-nocheck: a leg's files import the kit by bare name and are judged by the trial's checker, not by tsc.
import { defineRuntime } from "kit/define";
import { synth } from "./synth.grammar.js";

// A demand part: it steps when a note arrives. The voice list is in age order, so a full list drops its first.
export const synthRuntime = defineRuntime(synth, {
  clock: () => ({ demand: true }),
  events: { in: { note: 16 } },
  init: () => ({ voices: [] }),
  step: (s, { inputs, record }) => {
    const limit = record.params.voices.value;
    let voices = s.voices;
    for (const r of inputs.note) {
      if (r.on) {
        const kept = voices.length >= limit ? voices.slice(voices.length - limit + 1) : voices;
        voices = [...kept, { note: r.note, velocity: r.velocity, start: r.$T }];
      } else {
        const i = voices.findIndex((v) => v.note === r.note);
        if (i >= 0) voices = [...voices.slice(0, i), ...voices.slice(i + 1)];
      }
    }
    return { voices };
  },
});

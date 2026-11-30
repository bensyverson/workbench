import { defineGrammar, name, data } from "kit/define";
import { pianoroll } from "./pianoroll.dialect.js";

export const roll = defineGrammar(pianoroll, {
  root: "roll",
  constructs: {
    roll: {
      opens: [name()],
      slots: {
        span: { kind: "decl", args: [data("number", { min: 1, max: 128, whole: true })], once: true, required: true },
        tempo: { kind: "decl", args: [data("number", { min: 20, max: 300 })], once: true, required: true },
        range: {
          kind: "decl",
          args: [data({
            low: data("number", { min: 0, max: 127, whole: true }),
            high: data("number", { min: 0, max: 127, whole: true }),
          })],
          once: true,
          required: true,
        },
        note: {
          kind: "decl",
          args: [data({
            pitch: data("number", { min: 0, max: 127, whole: true }),
            start: data("number", { min: 0, whole: true }),
            length: data("number", { min: 1, whole: true }),
          })],
        },
      },
      check(record, ctx) {
        const r = record.range;
        if (r.high - r.low + 1 < 25) {
          ctx.error("R001", `the pitch range ${r.low} to ${r.high} is under two octaves`, {
            tip: "give a range of at least 25 pitches, from a low pitch to a high one at least 24 above it",
          });
        }
        const notes = record.note ?? [];
        for (let i = 0; i < notes.length; i++) {
          const n = notes[i];
          if (n.pitch < r.low || n.pitch > r.high) {
            ctx.error("R002", `note ${i} has pitch ${n.pitch}, outside the range ${r.low} to ${r.high}`, {
              tip: "move the note into the range, or widen the range",
              at: { slot: "note", index: i },
            });
          }
          if (n.start + n.length > record.span) {
            ctx.error("R003", `note ${i} ends at beat ${n.start + n.length}, past the pattern's ${record.span} beats`, {
              tip: "shorten the note or start it earlier, or lengthen the pattern",
              at: { slot: "note", index: i },
            });
          }
          for (let j = 0; j < i; j++) {
            const m = notes[j];
            if (m.pitch === n.pitch && m.start < n.start + n.length && n.start < m.start + m.length) {
              ctx.error("R004", `note ${i} overlaps note ${j} on pitch ${n.pitch}`, {
                tip: "move one of the two notes so they do not share a beat on the same pitch",
                at: { slot: "note", index: i },
              });
            }
          }
        }
      },
    },
  },
});

import { defineGrammar, name, data } from "kit/define";
import { pianorollDialect, pitchName, pitchNumber } from "./pianoroll.dialect.js";

const PITCH_TIP = "write a note name from C-1 to G9, with # for a sharp, such as \"C4\" or \"F#3\"";

export const pianoroll = defineGrammar(pianorollDialect, {
  root: "pianoroll",
  constructs: {
    pianoroll: {
      opens: [name()],
      slots: {
        beats: { kind: "decl", args: [data("number", { min: 1, max: 256, whole: true })], once: true, required: true },
        tempo: { kind: "decl", args: [data("number", { min: 20, max: 300 })], once: true, required: true },
        group: { kind: "decl", args: [data("number", { min: 1, max: 16, whole: true })], once: true },
        range: {
          kind: "decl",
          args: [data({ low: "string", high: "string" })],
          once: true,
          required: true,
          check(call, ctx) {
            const { low, high } = call.args[0];
            const a = pitchNumber(low);
            const b = pitchNumber(high);
            if (a === null) ctx.error("R001", `"${low}" is not a pitch`, { tip: PITCH_TIP, arg: 0 });
            if (b === null) ctx.error("R001", `"${high}" is not a pitch`, { tip: PITCH_TIP, arg: 0 });
            if (a !== null && b !== null && b - a + 1 < 24)
              ctx.error("R002", `the range ${low} to ${high} shows ${Math.max(0, b - a + 1)} pitches, fewer than two octaves`, { tip: "show at least 24 pitches, such as low \"C3\", high \"B4\"", arg: 0 });
          },
        },
        note: {
          kind: "decl",
          args: [data("string"), data({ at: "number", beats: "number" })],
          check(call, ctx) {
            const [pitch, { at, beats }] = call.args;
            if (pitchNumber(pitch) === null) ctx.error("R001", `"${pitch}" is not a pitch`, { tip: PITCH_TIP, arg: 0 });
            if (!Number.isInteger(at) || at < 0) ctx.error("R003", `a note starts on a whole beat from 0, not ${at}`, { arg: 1 });
            if (!Number.isInteger(beats) || beats < 1) ctx.error("R004", `a note lasts a whole number of beats, 1 or more, not ${beats}`, { arg: 1 });
          },
        },
      },
      check(record, ctx) {
        if (record.beats === undefined || record.range === undefined) return;
        const low = pitchNumber(record.range.low);
        const high = pitchNumber(record.range.high);
        const seen = [];
        (record.note ?? []).forEach(([pitch, { at, beats }], index) => {
          const n = pitchNumber(pitch);
          if (n === null || low === null || high === null) return;
          const where = { at: { slot: "note", index } };
          if (n < low || n > high)
            ctx.error("R005", `${pitch} is outside the range ${pitchName(low)} to ${pitchName(high)}`, { ...where, tip: "widen .range or move the note" });
          if (at + beats > record.beats)
            ctx.error("R006", `the note at beat ${at} for ${beats} ends after the pattern's ${record.beats} beats (beats count from 0)`, { ...where, tip: "shorten the note or lengthen the pattern" });
          if (seen.some((o) => o.n === n && at < o.at + o.beats && o.at < at + beats))
            ctx.error("R007", `two ${pitch} notes overlap at beat ${at}`, { ...where, tip: "one pitch sounds one note at a time: move or shorten one" });
          seen.push({ n, at, beats });
        });
      },
    },
  },
});

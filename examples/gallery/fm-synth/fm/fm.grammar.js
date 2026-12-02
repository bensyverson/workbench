import { defineGrammar, name, ref, data, listOf } from "kit/define";
import { fmDialect } from "./fm.dialect.js";
import { order } from "./graph.js";
import { noteHz, noteName, opHz } from "./pitch.js";

export const MAX_OPS = 8;

const whole = (min, max) => data("number", { min, max, whole: true });

export const fm = defineGrammar(fmDialect, {
  root: "fm",
  constructs: {
    fm: {
      opens: [name()],
      slots: {
        // One call holds every global, so a preset states them once and a slider edits one key.
        settings: {
          kind: "decl", once: true, required: true,
          args: [data({
            sampleRate: whole(8000, 96000), voices: whole(1, 16), bits: whole(4, 24),
            gain: data("number", { min: 0, max: 1 }), transpose: data("number", { min: -24, max: 24 }),
            stretch: data("number", { min: 0.25, max: 4 }),
            probe: data("number", { min: 0, max: 8 }), window: data("number", { min: 1, max: 200 }),
          })],
        },
        env: {
          kind: "decl", as: "envs",
          args: [name("env"), data({
            attack: data("number", { min: 0, max: 10 }), decay: data("number", { min: 0, max: 10 }),
            sustain: data("number", { min: 0, max: 1 }), release: data("number", { min: 0, max: 10 }),
          })],
        },
        // The envelope is a ref, so a slider reaches the shape at ":1.<key>".
        op: {
          kind: "decl", as: "ops",
          args: [name("op"), data({
            ratio: data("number", { min: 0, max: 24 }), level: data("number", { min: 0, max: 8 }),
            feedback: data("number", { min: 0, max: 4 }), detune: data("number", { min: -100, max: 100 }),
            fixed: data("number", { min: 0, max: 12000 }), vel: data("number", { min: 0, max: 1 }),
          }), ref("env")],
        },
        // The algorithm: one call per cable ("from modulates to, by amount") and one per carrier.
        mod: { kind: "decl", args: [ref("op"), ref("op"), data("number", { min: 0, max: 8 })] },
        heard: { kind: "decl", args: [ref("op")] },
        phrase: {
          kind: "decl", once: true, required: true,
          args: [data(listOf({
            note: data("number", { min: 0, max: 127 }), velocity: data("number", { min: 0, max: 1 }),
            start: data("number", { min: 0, max: 60 }), duration: data("number", { min: 0, max: 60 }),
          }, { min: 1 }))],
        },
      },
      check(record, ctx) {
        const names = Object.keys(record.ops);
        if (names.length > MAX_OPS) ctx.error("A002", `${names.length} operators; the state holds at most ${MAX_OPS}`, { tip: "drop an operator" });
        if (record.heard.length === 0) ctx.error("A003", "no operator is heard", { tip: "add .heard(\"<operator>\")" });
        record.mod.forEach(([from, to], index) => {
          if (from === to) ctx.error("A001", `operator '${from}' modulates itself: a cycle`, { at: { slot: "mod", index }, tip: "use the operator's feedback for self-modulation" });
        });
        if (order(names, record.mod) === null && record.mod.every(([f, t]) => f !== t)) {
          ctx.error("A001", "the operators modulate each other in a cycle", { tip: "remove one .mod(...) so the graph has no loop" });
        }
        const s = record.settings;
        if (record.heard.every((h) => record.ops[h][0].level === 0)) ctx.warn("A006", "every heard operator has level 0: the patch is silent", { tip: "raise a carrier's level" });
        // An operator above Nyquist folds back as a wrong pitch: say which note does it.
        for (const n of names) {
          const [shape] = record.ops[n];
          const worst = record.phrase.reduce((a, p) => (p.note > a ? p.note : a), 0) + s.transpose;
          const hz = opHz(shape, noteHz(Math.min(127, worst)));
          if (hz > s.sampleRate / 2) ctx.warn("A004", `operator '${n}' reaches ${Math.round(hz)} Hz on ${noteName(worst)}, above Nyquist (${s.sampleRate / 2} Hz): it will alias`, { tip: "lower its ratio or the transpose, or raise sampleRate" });
        }
      },
    },
  },
});

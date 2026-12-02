import { defineGrammar, name, ref, data, listOf } from "kit/define";
import { fmDialect } from "./fm.dialect.js";
import { order } from "./graph.js";

const MAX_OPS = 8;

export const fm = defineGrammar(fmDialect, {
  root: "fm",
  params: { slot: "param" },
  constructs: {
    fm: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        env: {
          kind: "decl", as: "envs",
          args: [name("env"), data({
            attack: data("number", { min: 0, max: 10 }), decay: data("number", { min: 0, max: 10 }),
            sustain: data("number", { min: 0, max: 1 }), release: data("number", { min: 0, max: 10 }),
          })],
        },
        // The envelope is a ref, so the knobs reach ratio, level and feedback at ":1.<key>".
        op: {
          kind: "decl", as: "ops",
          args: [name("op"), data({
            ratio: data("number", { min: 0, max: 32 }), level: data("number", { min: 0, max: 8 }),
            feedback: data("number", { min: 0, max: 4 }),
          }), ref("env")],
        },
        // The algorithm: one call per edge ("from modulates to") and one per operator heard.
        mod: { kind: "decl", args: [ref("op"), ref("op")] },
        heard: { kind: "decl", args: [ref("op")] },
        phrase: {
          kind: "decl", once: true, required: true,
          args: [data(listOf({
            note: data("number", { min: 0, max: 127 }), velocity: data("number", { min: 0, max: 1 }),
            start: data("number", { min: 0 }), duration: data("number", { min: 0 }),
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
      },
    },
  },
});

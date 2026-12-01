// @ts-nocheck: a leg's files import the kit by bare name and are judged by the trial's checker, not by tsc.
import { defineGrammar, name, data, ref } from "kit/define";
import { synthDialect } from "./synth.dialect.js";

const MAX_OPERATORS = 6;

/** Whether the modulation edges `{ from, to }` hold a cycle. @param {Array<{ from: string, to: string }>} edges */
function cyclic(edges) {
  const seen = new Set();
  const live = new Set();
  const visit = (/** @type {string} */ n) => {
    if (live.has(n)) return true;
    if (seen.has(n)) return false;
    seen.add(n); live.add(n);
    const found = edges.some((e) => e.from === n && visit(e.to));
    live.delete(n);
    return found;
  };
  return edges.some((e) => visit(e.from));
}

// synth("<name>").param(...).envelope(...).operator(...).modulate({ from, to }).output({ of }).phrase({ ... })
export const synth = defineGrammar(synthDialect, {
  root: "synth",
  params: { slot: "param" },
  constructs: {
    synth: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        envelope: { kind: "decl", args: [name("envelope"), data({ attack: data("number", { min: 0 }), decay: data("number", { min: 0 }), sustain: data("number", { min: 0, max: 1 }), release: data("number", { min: 0 }) })] },
        operator: { kind: "decl", args: [name("operator"), data({ ratio: data("number", { above: 0 }), level: data("number", { min: 0, max: 8 }), feedback: data("number", { min: 0, max: 4 }), env: ref("envelope") })] },
        modulate: { kind: "decl", args: [data({ from: ref("operator"), to: ref("operator") })] },
        output: { kind: "decl", args: [data({ of: ref("operator") })] },
        phrase: { kind: "decl", args: [data({ note: "number", velocity: "number", start: "number", duration: "number" })] },
      },
      check(record, ctx) {
        const ops = Object.keys(record.operator);
        if (ops.length > MAX_OPERATORS) ctx.error("A001", `a patch has at most ${MAX_OPERATORS} operators, and this one has ${ops.length}`, { tip: "remove an operator" });
        if (record.output.length === 0) ctx.error("A002", "a patch needs at least one .output({ of: <operator> }): nothing would be heard", { tip: "name the operator whose sound is heard" });
        record.modulate.forEach((e, index) => { if (e.from === e.to) ctx.error("A003", `operator ${e.from} modulates itself: use its feedback instead`, { at: { slot: "modulate", index } }); });
        if (cyclic(record.modulate.filter((e) => e.from !== e.to))) ctx.error("A004", "the modulation graph has a cycle: an operator would modulate itself through others", { tip: "break the loop; a self-loop is an operator's feedback" });
      },
    },
  },
});

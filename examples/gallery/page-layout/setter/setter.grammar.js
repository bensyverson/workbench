import { defineGrammar, name, data, oneOf, didYouMean } from "kit/define";
import { setterDialect } from "./setter.dialect.js";

const NUMBERS = { measure: 1, height: 1, size: 1, margin: 0, indent: 0, gap: 0 };
const CHOICES = { align: ["left", "justify", "center", "right"], breaks: ["firstfit", "balanced"] };
const SWITCHES = ["keep"];
const ALL = [...Object.keys(NUMBERS), ...Object.keys(CHOICES), ...SWITCHES];
export const MAX_TEXT = 3000;

function problem(key, p) {
  if (Object.hasOwn(NUMBERS, key)) {
    if (typeof p.value !== "number" || p.min === undefined || p.max === undefined) return "needs a number value with min and max";
    if (p.min < NUMBERS[key] || (key === "measure" && p.min < 20)) return `needs a min of at least ${key === "measure" ? 20 : NUMBERS[key]}`;
    if (p.value < p.min || p.value > p.max) return "has a value outside its min and max";
    return null;
  }
  if (Object.hasOwn(CHOICES, key)) {
    const allowed = CHOICES[key];
    // The view's menu cannot learn a param's options, so every Program declares them all.
    if (!allowed.includes(p.value) || p.options?.length !== allowed.length || !allowed.every((o) => p.options.includes(o))) return `takes a value from, and options listing all of, ${allowed.join(", ")}`;
    return null;
  }
  return typeof p.value === "boolean" ? null : "takes true or false";
}

export const setter = defineGrammar(setterDialect, {
  root: "setter",
  params: { slot: "param" },
  constructs: {
    setter: {
      opens: [name()],
      slots: {
        param: {
          kind: "decl",
          as: "params",
          args: [name("param"), data({ value: oneOf("number", "string", "boolean"), "min?": "number", "max?": "number", "options?": "string[]" })],
          check(call, ctx) {
            const [key, p] = call.args;
            if (!ALL.includes(key)) {
              ctx.error("R001", `the setter has no setting '${key}'`, { arg: 0, tip: `the settings are ${ALL.join(", ")}`, suggest: didYouMean(key, ALL) });
              return;
            }
            const why = problem(key, p);
            if (why) ctx.error("R002", `'${key}' ${why}`, { arg: 1 });
          },
        },
        text: {
          kind: "decl",
          args: [data("string")],
          once: true,
          required: true,
          check(call, ctx) {
            if ([...call.args[0]].length > MAX_TEXT) ctx.error("R003", `the text is longer than ${MAX_TEXT} characters`, { arg: 0 });
          },
        },
      },
      check(record, ctx) {
        const missing = ALL.filter((key) => !record.params?.[key]);
        if (missing.length > 0) ctx.error("R004", `missing settings: ${missing.join(", ")}`, { tip: 'declare each with .param("<name>", { value: <value>, … })' });
      },
    },
  },
});

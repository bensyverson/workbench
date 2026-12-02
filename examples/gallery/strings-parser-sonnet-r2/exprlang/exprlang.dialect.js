// @ts-nocheck
import { defineDialect, exact, struct } from "kit/define";

// The scaffold's Dialect: one lambda slot, `run`, in the CPU tier. It takes the source text and returns the answer
// below. What the checker reads is the value outputs at the bottom; do not rename them.
export const RESULT = struct({ parsed: "bool", ok: "bool", value: "f64", line: "f64", column: "f64", message: "str" });

export const exprDialect = defineDialect({
  name: "exprlang",
  numberType: "f64",
  spaces: { calc: { pure: true } },
  objects: { Params: { label: "the params ($)", members: {} }, Inputs: { label: "the inputs", members: {} } },
  globals: { $: "Params", inp: "Inputs" },
  inputs: { object: "Inputs", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {
    run: { params: ["str"], returns: RESULT, space: "calc", tier: "cpu" },
  },
  params: { object: "Params", name: "$" },
  environment: () => ({ objects: {} }),
  state: { source: "str", parsed: "bool", ok: "bool", value: "f64", errorLine: "f64", errorColumn: "f64", message: "str" },
  text: (s) => (s.ok ? `value ${s.value}` : s.parsed ? `error: ${s.message}` : `syntax error at ${s.errorLine}:${s.errorColumn}: ${s.message}`),
  ports: {
    in: {
      source: { seam: "Event<{ value: str }>", note: "the source text, whole, each time it changes" },
    },
    out: {
      parsed: { seam: "bool", from: "parsed", note: "the source is a program of the language" },
      ok: { seam: "bool", from: "ok", note: "it parsed and evaluated" },
      value: { seam: "f64", from: "value", note: "the result, 0 when not ok" },
      errorLine: { seam: "f64", from: "errorLine", note: "a syntax error's line from 1, else 0" },
      errorColumn: { seam: "f64", from: "errorColumn", note: "a syntax error's column from 1, in UTF-16 code units, else 0" },
      message: { seam: "str", from: "message", note: "why it did not parse or evaluate, else an empty string" },
    },
  },
});

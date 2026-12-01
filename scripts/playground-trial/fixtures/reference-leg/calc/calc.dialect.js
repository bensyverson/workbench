// @ts-nocheck
import { defineDialect, exact, struct, list } from "kit/define";

// A playground for a tiny expression language: two texts come in (a source and a grammar), and the run parses the
// source by the grammar, shows the tree and evaluates it. No lambdas: the parser is the runtime's.
export const calcDialect = defineDialect({
  name: "calc",
  numberType: "f64",
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} }, Inputs: { label: "the inputs", members: {} } },
  globals: { $: "Params", inp: "Inputs" },
  inputs: { object: "Inputs", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment: () => ({ objects: {} }),
  state: {
    source: "str", grammar: "str",
    grammarOk: "bool", grammarMessage: "str",
    parsed: "bool", errorLine: "f64", errorColumn: "f64", errorMessage: "str",
    ok: "bool", value: "f64", evalMessage: "str",
    ast: list(struct({ depth: "f64", rule: "str", text: "str" })),
  },
  text: (s) => (s.grammarOk ? (s.parsed ? (s.ok ? `value ${s.value}` : `parsed; ${s.evalMessage}`) : `error at ${s.errorLine}:${s.errorColumn}: ${s.errorMessage}`) : `grammar: ${s.grammarMessage}`),
  ports: {
    in: {
      source: { seam: "Event<{ value: str }>", note: "the source text, whole, each time it changes" },
      grammar: { seam: "Event<{ value: str }>", note: "the grammar text, whole, each time it changes" },
    },
    out: {
      parsed: { seam: "bool", from: "parsed", note: "the source parsed by the grammar" },
      ok: { seam: "bool", from: "ok", note: "it parsed and evaluated" },
      value: { seam: "f64", from: "value", note: "the result, 0 when not ok" },
      errorLine: { seam: "f64", from: "errorLine", note: "the parse error's line from 1, 0 when none" },
      errorColumn: { seam: "f64", from: "errorColumn", note: "the parse error's column from 1, 0 when none" },
      grammarOk: { seam: "bool", from: "grammarOk", note: "the grammar text is a usable grammar" },
    },
  },
});

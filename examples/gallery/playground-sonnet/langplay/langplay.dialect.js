import { defineDialect, list } from "kit/define";

export const langplayDialect = defineDialect({
  name: "langplay",
  state: {
    source: "str",
    grammar: "str",
    grammarOk: "bool",
    grammarMessage: "str",
    parsed: "bool",
    ok: "bool",
    value: "f64",
    errorLine: "f64",
    errorColumn: "f64",
    errorMessage: "str",
    errorLineText: "str",
    errorCaret: "str",
    evalMessage: "str",
    treeLines: list("str"),
  },
  ports: {
    in: {
      source: { seam: "Event<{ value: str }>", note: "the program text, whole, each time the source box changes" },
      grammar: { seam: "Event<{ value: str }>", note: "the grammar text, whole, each time the grammar box changes" },
    },
    out: {
      parsed: { seam: "bool", from: "parsed", note: "the grammar in force accepted the whole source" },
      ok: { seam: "bool", from: "ok", note: "the source parsed and was evaluated" },
      value: { seam: "f64", from: "value", note: "the result; 0 when not ok" },
      errorLine: { seam: "f64", from: "errorLine", note: "line of a parse error, from 1; 0 when the source parsed" },
      errorColumn: { seam: "f64", from: "errorColumn", note: "column of a parse error, from 1; 0 when the source parsed" },
      grammarOk: { seam: "bool", from: "grammarOk", note: "the grammar text is a usable grammar" },
    },
  },
  text(state) {
    const lines = [];
    lines.push(state.grammarOk ? "grammar: ok" : `grammar: not usable\n${state.grammarMessage}`);
    if (state.grammarOk) {
      if (state.parsed) lines.push(state.ok ? `value: ${state.value}` : `cannot evaluate: ${state.evalMessage}`);
      else lines.push(`parse error at line ${state.errorLine}, column ${state.errorColumn}: ${state.errorMessage}`);
    }
    return lines.join("\n");
  },
});

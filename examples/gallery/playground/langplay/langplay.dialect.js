import { defineDialect, list, struct } from "kit/define";

const LANGUAGE = struct({ id: "str", title: "str", blurb: "str" });
const SAMPLE = struct({ title: "str", note: "str" });
const PROBLEM = struct({ line: "f64", message: "str", severity: "str" });
const LEGEND = struct({ rule: "str", ci: "f64" });
const SEGMENT = struct({ text: "str", ci: "f64", rule: "str", node: "f64", sel: "bool", err: "bool" });
const ROW = struct({ id: "f64", depth: "f64", label: "str", text: "str", s: "f64", e: "f64", ci: "f64", kids: "f64", cut: "bool", sel: "bool" });
const RESULT_LINE = struct({ kind: "str", text: "str" });
const RULE_STAT = struct({ rule: "str", line: "f64", calls: "f64", hits: "f64", matches: "f64" });

export const langplayDialect = defineDialect({
  name: "langplay",
  state: {
    languages: list(LANGUAGE),
    language: "str",
    samples: list(SAMPLE),
    example: "f64",
    source: "str",
    grammar: "str",
    depth: "f64",
    simplify: "bool",
    selected: "f64",
    grammarOk: "bool",
    problems: list(PROBLEM),
    parsed: "bool",
    gaveUp: "str",
    errorIndex: "f64",
    errorLine: "f64",
    errorColumn: "f64",
    errorMessage: "str",
    errorFound: "str",
    expected: list("str"),
    errorLineText: "str",
    errorCaret: "str",
    legend: list(LEGEND),
    segments: list(SEGMENT),
    lineCount: "f64",
    rows: list(ROW),
    nodeCount: "f64",
    selInfo: "str",
    selText: "str",
    evalState: "str",
    evalOk: "bool",
    evalMessage: "str",
    resultLines: list(RESULT_LINE),
    result: "str",
    steps: "f64",
    budget: "f64",
    memoHits: "f64",
    ruleStats: list(RULE_STAT),
  },
  files: {
    languages: { kind: "json", path: "data/languages.json", note: "each starter language: title, blurb, and its named example programs" },
    calc: { kind: "text", path: "data/calc.peg", note: "the Calculator language's grammar" },
    lisp: { kind: "text", path: "data/lisp.peg", note: "the Lisp language's grammar" },
    json: { kind: "text", path: "data/json.peg", note: "the JSON language's grammar" },
    logic: { kind: "text", path: "data/logic.peg", note: "the Logic language's grammar" },
    bf: { kind: "text", path: "data/bf.peg", note: "the Brainfuck language's grammar" },
    own: { kind: "text", path: "data/own.peg", note: "the blank language's grammar" },
  },
  ports: {
    in: {
      source: { seam: "Event<{ value: str }>", note: "the program text, whole, each time the source box changes" },
      grammar: { seam: "Event<{ value: str }>", note: "the grammar text, whole, each time the grammar box changes" },
      pick: { seam: "Event<{ language: str, example: f64 }>", note: "load a starter language's example: its id and the example's place in its list (0 first); the grammar and source are replaced" },
      select: { seam: "Event<{ node: f64 }>", note: "mark the source a syntax-tree node covers: the node's id from the tree, or -1 for none" },
      depth: { seam: "Event<{ value: f64 }>", note: "how many levels of the syntax tree are listed" },
      simplify: { seam: "Event<{ value: bool }>", note: "fold a chain of single-child nodes over one span into one row" },
    },
    out: {
      language: { seam: "str", from: "language", note: "the id of the language last picked" },
      grammarOk: { seam: "bool", from: "grammarOk", note: "the grammar text is a usable grammar" },
      parsed: { seam: "bool", from: "parsed", note: "the grammar in force accepted the whole source" },
      ok: { seam: "bool", from: "evalOk", note: "the source parsed and its evaluator ran to the end" },
      result: { seam: "str", from: "result", note: "the evaluator's one-line result; empty when it did not run" },
      errorLine: { seam: "f64", from: "errorLine", note: "line of a parse error, from 1; 0 when the source parsed" },
      errorColumn: { seam: "f64", from: "errorColumn", note: "column of a parse error, in characters from 1; 0 when the source parsed" },
      nodes: { seam: "f64", from: "nodeCount", note: "how many nodes the syntax tree has; 0 when the source did not parse" },
    },
  },
  text(state) {
    const lines = [];
    lines.push(`language: ${state.language}; example ${state.example + 1} of ${state.samples.length}`);
    if (!state.grammarOk) {
      lines.push("grammar: not usable");
      for (const p of state.problems) if (p.severity === "error") lines.push(`  line ${p.line}: ${p.message}`);
    } else {
      const warnings = state.problems.length;
      lines.push(warnings > 0 ? `grammar: ok, ${warnings} warning${warnings === 1 ? "" : "s"}` : "grammar: ok");
      if (state.gaveUp !== "") lines.push(`parse: ${state.gaveUp}`);
      else if (state.parsed) lines.push(`parse: ok, ${state.nodeCount} nodes, ${state.steps} steps`);
      else lines.push(`parse error at line ${state.errorLine}, column ${state.errorColumn}: ${state.errorMessage}`);
      if (state.evalState === "ok") lines.push(`result: ${state.result}`);
      else if (state.evalState === "error") lines.push(`cannot evaluate: ${state.evalMessage}`);
      else if (state.evalState === "none") lines.push(state.evalMessage);
    }
    if (state.selInfo !== "") lines.push(`selected: ${state.selInfo}`);
    return lines.join("\n");
  },
});

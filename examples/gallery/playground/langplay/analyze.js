// Everything the playground knows after a grammar, a source and the view settings: the one function
// the runtime calls. Returns the analysis fields of the state.
import { parseGrammar } from "./peg-grammar.js";
import { runParse, lineCol, STEP_BUDGET } from "./peg-run.js";
import { flatten, legendOf, ownersOf, rowsOf, segmentsOf, selectionInfo } from "./tree.js";
import { evaluate, hasEvaluator } from "./evaluators.js";

export const emptyAnalysis = () => ({
  grammarOk: false, problems: [],
  parsed: false, gaveUp: "", errorIndex: -1, errorLine: 0, errorColumn: 0, errorMessage: "", errorFound: "", expected: [],
  errorLineText: "", errorCaret: "",
  legend: [], segments: [], lineCount: 1, rows: [], nodeCount: 0, selected: -1, selInfo: "", selText: "",
  evalState: "", evalOk: false, evalMessage: "", resultLines: [], result: "",
  steps: 0, budget: STEP_BUDGET, memoHits: 0, ruleStats: [],
});

// q: { language, source, grammar, depth, simplify, selected }
export function analyze(q) {
  const out = emptyAnalysis();
  const text = q.source;
  out.lineCount = text.split("\n").length;
  out.segments = [{ text, ci: -1, rule: "", node: -1, sel: false, err: false }];
  const g = parseGrammar(q.grammar);
  out.problems = [
    ...(g.problems ?? []).map((p) => ({ line: p.line, message: p.message, severity: "error" })),
    ...g.warnings.map((p) => ({ line: p.line, message: p.message, severity: "warning" })),
  ];
  if (!g.ok) return out;
  out.grammarOk = true;
  let res;
  try {
    res = runParse(g, text);
  } catch (err) {
    out.gaveUp = `the parser failed: ${err.message}`;
    return out;
  }
  out.steps = res.steps;
  out.memoHits = res.memoHits;
  out.ruleStats = res.stats;
  if (res.gaveUp) { out.gaveUp = res.gaveUp; return out; }
  if (!res.parsed) {
    const at = lineCol(text, res.index);
    const lineStart = text.lastIndexOf("\n", res.index - 1) + 1;
    const lineText = text.split("\n")[at.line - 1] ?? "";
    const before = text.slice(lineStart, res.index);
    out.errorIndex = res.index;
    out.errorLine = at.line;
    out.errorColumn = at.column;
    out.errorMessage = res.message;
    out.errorFound = res.found;
    out.expected = res.expected;
    out.errorLineText = lineText.replace(/\r$/, "");
    out.errorCaret = before.replace(/[^\t]/g, " ") + "^";
    out.segments = segmentsOf(text, [], new Array(text.length).fill(-1), new Map(), -1, res.index);
    return out;
  }
  out.parsed = true;
  const flat = flatten(res.tree);
  const own = ownersOf(flat, text.length);
  const { ci, legend } = legendOf(flat, own, text);
  const selected = q.selected >= 0 && q.selected < flat.length ? q.selected : -1;
  out.selected = selected;
  out.nodeCount = flat.length;
  out.legend = legend.slice(0, 24);
  out.rows = rowsOf(flat, text, q.depth, q.simplify, selected, ci);
  out.segments = segmentsOf(text, flat, own, ci, selected, -1);
  const sel = selectionInfo(flat, text, selected);
  out.selInfo = sel.info;
  out.selText = sel.text;
  if (!hasEvaluator(q.language)) {
    out.evalState = "none";
    out.evalMessage = "this language has no evaluator: the tree above is its whole output";
    return out;
  }
  const ev = evaluate(q.language, res.tree, text);
  out.resultLines = ev.lines;
  if (ev.ok) { out.evalState = "ok"; out.evalOk = true; out.result = ev.value; } else { out.evalState = "error"; out.evalMessage = ev.message; }
  return out;
}

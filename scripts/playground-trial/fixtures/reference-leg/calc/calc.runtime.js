// @ts-nocheck
import { defineRuntime } from "kit/define";
import { calc } from "./calc.grammar.js";
import { DEFAULT_GRAMMAR, DEFAULT_SOURCE } from "./defaults.js";
import { parseGrammar, parse, place, GrammarError } from "./peg.js";
import { evaluate, EvalError } from "./evaluate.js";

/** The whole state for a pair of texts. Nothing here throws: a bad grammar, a failed parse and a failed evaluation are state. */
function compute(source, grammar) {
  const s = { source, grammar, grammarOk: false, grammarMessage: "", parsed: false, errorLine: 0, errorColumn: 0, errorMessage: "", ok: false, value: 0, evalMessage: "", ast: [] };
  let result;
  try {
    result = parse(parseGrammar(grammar), source);
    s.grammarOk = true;
  } catch (e) {
    s.grammarMessage = e instanceof GrammarError ? e.message : `the grammar could not be run: ${e?.message ?? e}`;
    return s;
  }
  if (!result.ok) {
    const at = place(source, result.at);
    Object.assign(s, { errorLine: at.line, errorColumn: at.column, errorMessage: result.expected.length ? `expected ${result.expected.slice(0, 6).join(" or ")}` : "unexpected input" });
    return s;
  }
  s.parsed = true;
  const out = [];
  const walk = (n, depth) => { out.push({ depth, rule: n.rule, text: n.kids.length === 0 ? source.slice(n.from, n.to) : "" }); for (const k of n.kids) walk(k, depth + 1); };
  walk(result.node, 0);
  s.ast = out.slice(0, 400);
  try { s.value = evaluate(result.node, source); s.ok = true; } catch (e) { s.evalMessage = e instanceof EvalError ? e.message : `could not evaluate: ${e?.message ?? e}`; }
  return s;
}

export const calcRuntime = defineRuntime(calc, {
  clock: () => ({ demand: true }),
  init: () => compute(DEFAULT_SOURCE, DEFAULT_GRAMMAR),
  step(state, { inputs }) {
    const src = inputs.source.length ? inputs.source[inputs.source.length - 1].value : state.source;
    const gram = inputs.grammar.length ? inputs.grammar[inputs.grammar.length - 1].value : state.grammar;
    return src === state.source && gram === state.grammar ? state : compute(src, gram);
  },
  events: { in: { source: 8, grammar: 8 }, out: {} },
});

// Evaluates the tree of the boolean-logic grammar over every assignment of its variables: a truth
// table and a verdict. Nodes by rule name: Formula, Iff, Imp, Or, And, Not, Atom, Const, Var.
import { fail, guarded, kidOf, kidsOf, line, needKid } from "./evalkit.js";

const MAX_VARS = 6;

export function evaluateLogic(root, text) {
  return guarded((lines) => {
    if (root.r !== "Formula") fail(`the evaluator reads trees whose start rule is named Formula; this grammar starts at '${root.r}'`);
    const src = (n) => text.slice(n.s, n.e);
    const names = [];
    const collect = [root];
    // Variables in the order they first appear in the text.
    const all = [];
    while (collect.length) {
      const n = collect.pop();
      if (n.r === "Var") all.push(n);
      for (let i = n.k.length - 1; i >= 0; i--) collect.push(n.k[i]);
    }
    for (const v of all) if (!names.includes(src(v))) names.push(src(v));
    if (names.length > MAX_VARS) fail(`${names.length} variables would need ${2 ** names.length} rows; this playground tabulates up to ${MAX_VARS}`);
    function ev(n, env) {
      switch (n.r) {
        case "Formula": return ev(needKid(n, "Iff"), env);
        case "Iff": { const p = kidsOf(n, "Imp").map((x) => ev(x, env)); return p.reduce((a, b) => a === b); }
        case "Imp": { const a = ev(needKid(n, "Or"), env); const rest = kidOf(n, "Imp"); return rest ? !a || ev(rest, env) : a; }
        case "Or": return kidsOf(n, "And").some((x) => ev(x, env));
        case "And": return kidsOf(n, "Not").every((x) => ev(x, env));
        case "Not": return kidOf(n, "Not") ? !ev(kidOf(n, "Not"), env) : ev(needKid(n, "Atom"), env);
        case "Atom": { const k = needKid(n, "Iff", "Const", "Var"); return ev(k, env); }
        case "Const": return src(n) === "true" || src(n) === "1";
        case "Var": return env.get(src(n));
        default: return fail(`the evaluator does not know a '${n.r}' node`);
      }
    }
    const rows = [];
    for (let m = 0; m < 2 ** names.length; m++) {
      const env = new Map(names.map((nm, i) => [nm, ((m >> (names.length - 1 - i)) & 1) === 1]));
      rows.push({ bits: names.map((nm) => (env.get(nm) ? 1 : 0)), result: ev(root, env) });
    }
    const trues = rows.filter((r) => r.result).length;
    const verdict = trues === rows.length ? "a tautology: true in every row" : trues === 0 ? "a contradiction: false in every row" : `satisfiable but not a tautology: true in ${trues} of ${rows.length} rows`;
    lines.push(line("value", verdict));
    lines.push(line("head", "truth table"));
    lines.push(line("code", `${[...names, "result"].join("  ")}`));
    for (const r of rows) lines.push(line("code", `${[...r.bits, r.result ? 1 : 0].map((b, i) => String(b).padEnd((names[i] ?? "result").length)).join("  ")}`));
    return verdict;
  });
}

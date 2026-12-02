// Everything the playground knows after a source and a grammar: the one function the runtime calls.
import { parseGrammar, runParse, describeProblems } from "./peg.js";
import { evaluate } from "./calc.js";

const MAX_TREE_LINES = 2000;

function quote(s) {
  const t = s.length > 60 ? s.slice(0, 57) + "..." : s;
  return '"' + t.replace(/\\/g, "\\\\").replace(/\n/g, "\\n").replace(/\t/g, "\\t").replace(/"/g, '\\"') + '"';
}

function treeLines(root, text) {
  const out = [];
  const shown = (n) => text.slice(n.s, n.e).trim() !== "";
  const visit = (node, depth) => {
    if (out.length > MAX_TREE_LINES) return;
    const names = [node.r];
    let cur = node;
    for (;;) {
      const vk = cur.k.filter(shown);
      if (vk.length !== 1) break;
      cur = vk[0];
      names.push(cur.r);
    }
    const vk = cur.k.filter(shown);
    const indent = "  ".repeat(Math.min(depth, 40));
    if (vk.length === 0) out.push(`${indent}${names.join(" > ")} ${quote(text.slice(cur.s, cur.e))}`);
    else {
      out.push(`${indent}${names.join(" > ")}`);
      for (const k of vk) visit(k, depth + 1);
    }
  };
  visit(root, 0);
  if (out.length > MAX_TREE_LINES) { out.length = MAX_TREE_LINES; out.push(`... the tree is cut at ${MAX_TREE_LINES} lines`); }
  return out;
}

export function analyze(source, grammarText) {
  const r = {
    source, grammar: grammarText,
    grammarOk: false, grammarMessage: "", parsed: false, ok: false, value: 0,
    errorLine: 0, errorColumn: 0, errorMessage: "", errorLineText: "", errorCaret: "",
    evalMessage: "", treeLines: [],
  };
  const g = parseGrammar(grammarText);
  if (!g.ok) { r.grammarMessage = describeProblems(g.problems); return r; }
  r.grammarOk = true;
  let res;
  try {
    res = runParse(g, source);
  } catch (err) {
    r.errorMessage = `the parser failed: ${err.message}`;
    return r;
  }
  if (res.gaveUp) { r.errorMessage = res.gaveUp; return r; }
  if (!res.parsed) {
    r.errorLine = res.line;
    r.errorColumn = res.column;
    r.errorMessage = res.message;
    r.errorLineText = source.split("\n")[res.line - 1] ?? "";
    r.errorCaret = " ".repeat(res.column - 1) + "^";
    return r;
  }
  r.parsed = true;
  try {
    r.treeLines = treeLines(res.tree, source);
  } catch (err) {
    r.treeLines = ["the tree is nested too deeply to list"];
  }
  const ev = evaluate(res.tree, source);
  if (ev.ok) { r.ok = true; r.value = ev.value; } else r.evalMessage = ev.message;
  return r;
}

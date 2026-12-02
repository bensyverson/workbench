// Reads a PEG grammar from text (parseGrammar) into rules and checks it. peg-run.js runs the rules.
// Notation: Name = expr (or Name <- expr); "lit" 'lit' [class] [^class] . ( ) / * + ? & !
// A rule's name starting with _ makes it silent: it matches text but leaves no tree node.

const OPS = "=/*+?&!()";

function escapeShow(s) {
  return s.replace(/\\/g, "\\\\").replace(/\n/g, "\\n").replace(/\t/g, "\\t").replace(/\r/g, "\\r").replace(/"/g, '\\"');
}

// ---- tokens of one physical line ----
function tokenizeLine(line, lineNo, problems) {
  const toks = [];
  let i = 0;
  const bad = (m) => problems.push({ line: lineNo, message: m });
  while (i < line.length) {
    const c = line[i];
    if (c === " " || c === "\t" || c === "\r") { i++; continue; }
    if (c === "#") break;
    const col = i + 1;
    if (c === '"' || c === "'") {
      let s = "", j = i + 1, closed = false;
      while (j < line.length) {
        const d = line[j];
        if (d === c) { closed = true; j++; break; }
        if (d === "\\") {
          const e = line[j + 1];
          const map = { n: "\n", t: "\t", r: "\r", "\\": "\\", '"': '"', "'": "'" };
          if (e !== undefined && map[e] !== undefined) { s += map[e]; j += 2; continue; }
          bad(`unknown escape '\\${e ?? ""}' in a literal (column ${j + 1})`);
          j += 2; continue;
        }
        s += d; j++;
      }
      if (!closed) { bad(`the literal that opens at column ${col} is not closed`); return toks; }
      toks.push({ t: "str", v: s, col });
      i = j; continue;
    }
    if (c === "[") {
      let j = i + 1, neg = false;
      if (line[j] === "^") { neg = true; j++; }
      const ranges = [];
      let closed = false;
      const readChar = () => {
        const d = line[j];
        if (d === "\\") {
          const e = line[j + 1];
          const map = { "]": "]", "\\": "\\", n: "\n", t: "\t", "-": "-", r: "\r" };
          if (e !== undefined && map[e] !== undefined) { j += 2; return map[e]; }
          bad(`unknown escape '\\${e ?? ""}' in a class (column ${j + 1})`);
          j += 2; return "?";
        }
        j++; return d;
      };
      while (j < line.length) {
        if (line[j] === "]") { closed = true; j++; break; }
        const a = readChar();
        if (line[j] === "-" && j + 1 < line.length && line[j + 1] !== "]") {
          j++;
          const b = readChar();
          if (a > b) bad(`the range '${a}-${b}' in the class at column ${col} runs backwards`);
          ranges.push([a, b]);
        } else ranges.push([a, a]);
      }
      if (!closed) { bad(`the class that opens at column ${col} is not closed`); return toks; }
      if (ranges.length === 0) bad(`the class at column ${col} is empty`);
      toks.push({ t: "cls", neg, ranges, src: line.slice(i, j), col });
      i = j; continue;
    }
    if (c === ".") { toks.push({ t: "any", col }); i++; continue; }
    if (/[A-Za-z_]/.test(c)) {
      let j = i + 1;
      while (j < line.length && /[A-Za-z0-9_]/.test(line[j])) j++;
      toks.push({ t: "name", v: line.slice(i, j), col });
      i = j; continue;
    }
    if (c === "<" && line[i + 1] === "-") { toks.push({ t: "op", v: "=", col }); i += 2; continue; }
    if (OPS.includes(c)) { toks.push({ t: "op", v: c, col }); i++; continue; }
    bad(`unexpected character '${c}' (column ${col})`);
    i++;
  }
  return toks;
}

const showTok = (t) => (t === undefined ? "the end of the rule" : t.t === "str" ? `"${escapeShow(t.v)}"` : t.t === "cls" ? t.src : t.t === "any" ? "." : `'${t.v}'`);

// ---- expression parser over tokens ----
function parseExpr(toks, lineNo, problems) {
  let p = 0;
  const bad = (m) => { problems.push({ line: lineNo, message: m }); };
  const isOp = (v) => toks[p] && toks[p].t === "op" && toks[p].v === v;
  function alt() {
    const items = [seq()];
    while (isOp("/")) { p++; items.push(seq()); }
    return items.length === 1 ? items[0] : { k: "alt", a: items };
  }
  function startsPrimary() {
    const t = toks[p];
    if (!t) return false;
    if (t.t === "str" || t.t === "cls" || t.t === "any" || t.t === "name") {
      // a name followed by '=' would be the next rule; rules are separate here, so '=' is simply unexpected
      return true;
    }
    return t.t === "op" && (t.v === "(" || t.v === "&" || t.v === "!");
  }
  function seq() {
    const items = [];
    while (startsPrimary()) items.push(prefix());
    if (items.length === 0) {
      bad(`an expression was expected, found ${showTok(toks[p])}`);
      return { k: "lit", s: "" };
    }
    return items.length === 1 ? items[0] : { k: "seq", a: items };
  }
  function prefix() {
    if (isOp("&")) { p++; return { k: "and", e: suffix() }; }
    if (isOp("!")) { p++; return { k: "not", e: suffix() }; }
    return suffix();
  }
  function suffix() {
    let e = primary();
    while (toks[p] && toks[p].t === "op" && (toks[p].v === "*" || toks[p].v === "+" || toks[p].v === "?")) {
      const v = toks[p].v; p++;
      e = { k: "rep", e, min: v === "+" ? 1 : 0, max: v === "?" ? 1 : Infinity, line: lineNo };
    }
    return e;
  }
  function primary() {
    const t = toks[p];
    if (!t) { bad("an expression was expected, found the end of the rule"); return { k: "lit", s: "" }; }
    if (t.t === "str") { p++; return { k: "lit", s: t.v }; }
    if (t.t === "cls") { p++; return { k: "cls", neg: t.neg, r: t.ranges, src: t.src }; }
    if (t.t === "any") { p++; return { k: "any" }; }
    if (t.t === "name") { p++; return { k: "ref", n: t.v, line: lineNo }; }
    if (t.t === "op" && t.v === "(") {
      p++;
      const e = alt();
      if (isOp(")")) p++; else bad(`')' was expected to close the group, found ${showTok(toks[p])}`);
      return e;
    }
    bad(`an expression was expected, found ${showTok(t)}`);
    p++;
    return { k: "lit", s: "" };
  }
  const e = alt();
  if (p < toks.length) bad(`unexpected ${showTok(toks[p])} after the expression`);
  return e;
}

// ---- checks over the rules ----
function nullableOf(e, nul) {
  switch (e.k) {
    case "lit": return e.s === "";
    case "cls": case "any": return false;
    case "ref": return nul.get(e.n) === true;
    case "seq": return e.a.every((x) => nullableOf(x, nul));
    case "alt": return e.a.some((x) => nullableOf(x, nul));
    case "rep": return e.min === 0 || nullableOf(e.e, nul);
    default: return true; // and, not
  }
}
function leftRefs(e, nul, out) {
  switch (e.k) {
    case "ref": out.add(e.n); break;
    case "seq": for (const x of e.a) { leftRefs(x, nul, out); if (!nullableOf(x, nul)) break; } break;
    case "alt": for (const x of e.a) leftRefs(x, nul, out); break;
    case "rep": case "and": case "not": leftRefs(e.e, nul, out); break;
    default: break;
  }
}
function walk(e, f) {
  f(e);
  if (e.a) for (const x of e.a) walk(x, f);
  if (e.e) walk(e.e, f);
}

export function parseGrammar(text) {
  const problems = [];
  const rules = new Map();
  const order = [];
  try {
    const lines = String(text).split("\n");
    const logical = [];
    let cur = null;
    lines.forEach((raw, idx) => {
      const lineNo = idx + 1;
      const line = raw.replace(/\r$/, "");
      const first = line.trim();
      if (first === "" || first[0] === "#") return;
      const toks = tokenizeLine(line, lineNo, problems);
      if (line[0] === " " || line[0] === "\t") {
        if (!cur) { problems.push({ line: lineNo, message: "this line continues a rule, but no rule comes before it" }); return; }
        cur.toks.push(...toks);
      } else {
        cur = { line: lineNo, toks };
        logical.push(cur);
      }
    });
    for (const r of logical) {
      const t = r.toks;
      if (!t[0] || t[0].t !== "name") { problems.push({ line: r.line, message: `a rule starts with a name, found ${showTok(t[0])}` }); continue; }
      if (!t[1] || t[1].t !== "op" || t[1].v !== "=") { problems.push({ line: r.line, message: `'=' was expected after the name '${t[0].v}', found ${showTok(t[1])}` }); continue; }
      const body = parseExpr(t.slice(2), r.line, problems);
      if (rules.has(t[0].v)) { problems.push({ line: r.line, message: `the rule '${t[0].v}' is defined twice` }); continue; }
      rules.set(t[0].v, { name: t[0].v, line: r.line, body });
      order.push(t[0].v);
    }
    if (order.length === 0 && problems.length === 0) problems.push({ line: 1, message: "the grammar has no rules" });
    // undefined names
    for (const r of rules.values()) {
      walk(r.body, (e) => {
        if (e.k === "ref" && !rules.has(e.n)) problems.push({ line: e.line, message: `the rule '${e.n}' is not defined` });
      });
    }
    if (problems.length === 0) {
      const nul = new Map();
      for (const n of order) nul.set(n, false);
      for (let changed = true; changed;) {
        changed = false;
        for (const r of rules.values()) {
          if (!nul.get(r.name) && nullableOf(r.body, nul)) { nul.set(r.name, true); changed = true; }
        }
      }
      for (const r of rules.values()) {
        walk(r.body, (e) => {
          if (e.k === "rep" && e.max === Infinity && nullableOf(e.e, nul)) {
            problems.push({ line: e.line, message: `in the rule '${r.name}', a repeated part can match nothing, so the repeat would never end` });
          }
        });
      }
      const edges = new Map();
      for (const r of rules.values()) { const s = new Set(); leftRefs(r.body, nul, s); edges.set(r.name, s); }
      for (const r of rules.values()) {
        // is r reachable from itself through left edges?
        const seen = new Set();
        const path = [];
        const dfs = (n) => {
          for (const m of edges.get(n)) {
            if (m === r.name) { path.push(m); return true; }
            if (seen.has(m)) continue;
            seen.add(m);
            path.push(m);
            if (dfs(m)) return true;
            path.pop();
          }
          return false;
        };
        if (dfs(r.name)) {
          problems.push({ line: r.line, message: `the rule '${r.name}' is left-recursive: it calls itself without consuming text (${[r.name, ...path].join(" -> ")})` });
        }
      }
    }
  } catch (err) {
    problems.push({ line: 1, message: err instanceof RangeError ? "the grammar is nested too deeply to read" : `the grammar could not be read: ${err.message}` });
  }
  problems.sort((a, b) => a.line - b.line);
  if (problems.length) return { ok: false, problems, warnings: [] };
  const start = [...rules.keys()][0];
  return { ok: true, rules, start, warnings: unusedRules(rules, start) };
}

// A rule the start rule can never reach is dead weight, usually a typo; a warning, not an error.
function unusedRules(rules, start) {
  const seen = new Set([start]);
  const todo = [start];
  while (todo.length) {
    const r = rules.get(todo.pop());
    walk(r.body, (e) => {
      if (e.k === "ref" && !seen.has(e.n)) { seen.add(e.n); todo.push(e.n); }
    });
  }
  const out = [];
  for (const r of rules.values()) {
    if (!seen.has(r.name)) out.push({ line: r.line, message: `the rule '${r.name}' is never used by '${start}' or by anything it reaches` });
  }
  return out;
}

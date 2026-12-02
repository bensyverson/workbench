// A small PEG interpreter. The grammar is read from text at run time (parseGrammar),
// then run over a source text (runParse) with memoisation and a step budget.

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
  if (problems.length) return { ok: false, problems };
  return { ok: true, rules, start: [...rules.keys()][0] };
}

export function describeProblems(problems) {
  const shown = problems.slice(0, 10).map((p) => `line ${p.line}: ${p.message}`);
  if (problems.length > 10) shown.push(`… and ${problems.length - 10} more`);
  return shown.join("\n");
}

// ---- running a grammar over a text ----
class Budget extends Error {}

const clsMatch = (e, c) => {
  let inside = false;
  for (const [a, b] of e.r) if (c >= a && c <= b) { inside = true; break; }
  return inside !== e.neg;
};

export function runParse(g, text, budget = 3000000) {
  const n = text.length;
  let far = -1, expected = new Set(), quiet = 0, steps = 0;
  const memo = new Map();
  for (const k of g.rules.keys()) memo.set(k, new Map());
  const fail = (i, d) => {
    if (quiet) return;
    if (i > far) { far = i; expected = new Set(); }
    if (i === far) expected.add(d);
  };
  function ev(e, i, kids) {
    if (++steps > budget) throw new Budget();
    switch (e.k) {
      case "lit":
        if (text.startsWith(e.s, i)) return i + e.s.length;
        fail(i, `"${escapeShow(e.s)}"`); return -1;
      case "cls": {
        if (i < n) {
          const cp = text.codePointAt(i);
          const ch = String.fromCodePoint(cp);
          if (clsMatch(e, ch)) return i + ch.length;
        }
        fail(i, e.src); return -1;
      }
      case "any":
        if (i < n) return i + (text.codePointAt(i) > 0xffff ? 2 : 1);
        fail(i, "any character"); return -1;
      case "ref": {
        const m = memo.get(e.n);
        const key = i * 2 + (quiet ? 1 : 0);
        let hit = m.get(key);
        if (hit === undefined) {
          const k = [];
          const end = ev(g.rules.get(e.n).body, i, k);
          hit = { end, node: end >= 0 ? { r: e.n, s: i, e: end, k } : null };
          m.set(key, hit);
        }
        if (hit.end >= 0) kids.push(hit.node);
        return hit.end;
      }
      case "seq": {
        const kl = kids.length;
        let j = i;
        for (const x of e.a) { j = ev(x, j, kids); if (j < 0) { kids.length = kl; return -1; } }
        return j;
      }
      case "alt":
        for (const x of e.a) {
          const kl = kids.length;
          const r = ev(x, i, kids);
          if (r >= 0) return r;
          kids.length = kl;
        }
        return -1;
      case "rep": {
        const kl0 = kids.length;
        let j = i, count = 0;
        while (count < e.max) {
          const kl = kids.length;
          const r = ev(e.e, j, kids);
          if (r < 0) { kids.length = kl; break; }
          count++;
          if (r === j) break;
          j = r;
        }
        if (count < e.min) { kids.length = kl0; return -1; }
        return j;
      }
      case "and": case "not": {
        quiet++;
        const r = ev(e.e, i, []);
        quiet--;
        return (r >= 0) === (e.k === "and") ? i : -1;
      }
      default: return -1;
    }
  }
  const top = [];
  let end;
  try {
    end = ev({ k: "ref", n: g.start }, 0, top);
  } catch (err) {
    if (err instanceof Budget) return { gaveUp: "the parse gave up after too much work (a grammar or a source that backtracks without end)" };
    if (err instanceof RangeError) return { gaveUp: "the source is nested too deeply for this parser" };
    throw err;
  }
  if (end === n) return { parsed: true, tree: top[0] };
  let idx = Math.max(far, end);
  let exp = idx === far ? new Set(expected) : new Set();
  if (end >= 0 && end === idx) exp.add("end of input");
  if (idx < 0) { idx = 0; }
  const list = [...exp].sort();
  const shown = list.slice(0, 8).join(", ") + (list.length > 8 ? ", …" : "");
  const found = idx < n ? `'${escapeShow(String.fromCodePoint(text.codePointAt(idx)))}'` : "the end of the input";
  const message = list.length ? `expected ${shown}; found ${found}` : `unexpected ${found}`;
  let line = 1, last = -1;
  for (let k = 0; k < idx; k++) if (text.charCodeAt(k) === 10) { line++; last = k; }
  return { parsed: false, index: idx, line, column: idx - last, message };
}

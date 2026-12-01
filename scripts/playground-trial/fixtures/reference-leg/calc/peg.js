// @ts-nocheck
// A small PEG: the grammar's text is parsed into rules, and an interpreter with a memo (packrat) runs them over a
// source. Plain JavaScript in a trusted runtime module: Bench cannot index a string or grow a list.

export class GrammarError extends Error {}

const NAME = /^[A-Za-z_][A-Za-z0-9_]*/;
const ESCAPES = { n: "\n", t: "\t", r: "\r", "\\": "\\", '"': '"', "'": "'", "]": "]", "[": "[", "-": "-", "^": "^" };

/** @param {string} text  @returns {Map<string, any>} rule name -> expression; the first rule is the start */
export function parseGrammar(text) {
  const chunks = [];
  for (const line of text.split("\n")) {
    if (/^\s*(#.*)?$/.test(line)) continue;
    if (/^\s/.test(line) && chunks.length) chunks[chunks.length - 1] += ` ${line}`;
    else chunks.push(line);
  }
  const rules = new Map();
  for (const chunk of chunks) {
    const m = /^([A-Za-z_][A-Za-z0-9_]*)\s*=(.*)$/s.exec(chunk);
    if (!m) throw new GrammarError(`a rule is written <name> = <expression>, not "${chunk.slice(0, 30)}"`);
    if (rules.has(m[1])) throw new GrammarError(`the rule ${m[1]} is defined twice`);
    rules.set(m[1], parseBody(m[2], m[1]));
  }
  if (rules.size === 0) throw new GrammarError("the grammar has no rule");
  for (const [name, expr] of rules) checkRefs(expr, rules, name);
  return rules;
}

function checkRefs(e, rules, inRule) {
  if (e.t === "ref" && !rules.has(e.name)) throw new GrammarError(`rule ${inRule} uses ${e.name}, which is not defined`);
  for (const k of e.items ?? (e.item ? [e.item] : [])) checkRefs(k, rules, inRule);
}

function parseBody(body, rule) {
  let i = 0;
  const fail = (why) => { throw new GrammarError(`in rule ${rule}: ${why}`); };
  const skip = () => {
    for (;;) {
      while (i < body.length && /\s/.test(body[i])) i++;
      if (body[i] === "#") while (i < body.length && body[i] !== "\n") i++;
      else return;
    }
  };
  const escape = () => {
    const c = body[++i];
    if (c === undefined || !(c in ESCAPES)) fail(`an unknown escape \\${c ?? ""}`);
    i++;
    return ESCAPES[c];
  };
  const choice = () => {
    const items = [seq()];
    for (skip(); body[i] === "/"; skip()) { i++; items.push(seq()); }
    return items.length === 1 ? items[0] : { t: "choice", items };
  };
  const seq = () => {
    const items = [];
    for (skip(); i < body.length && !"/)".includes(body[i]); skip()) items.push(prefix());
    if (items.length === 0) fail("an empty alternative");
    return items.length === 1 ? items[0] : { t: "seq", items };
  };
  const prefix = () => {
    skip();
    if (body[i] === "&" || body[i] === "!") { const t = body[i++] === "&" ? "and" : "not"; return { t, item: suffix() }; }
    return suffix();
  };
  const suffix = () => {
    let e = primary();
    if (body[i] === "*" || body[i] === "+" || body[i] === "?") e = { t: { "*": "star", "+": "plus", "?": "opt" }[body[i++]], item: e };
    return e;
  };
  const primary = () => {
    skip();
    const c = body[i];
    if (c === '"' || c === "'") {
      let s = "";
      for (i++; i < body.length && body[i] !== c; ) s += body[i] === "\\" ? escape() : body[i++];
      if (body[i] !== c) fail("a literal is not closed");
      i++;
      if (s === "") fail("an empty literal");
      return { t: "lit", text: s };
    }
    if (c === "[") {
      i++;
      const negate = body[i] === "^";
      if (negate) i++;
      const ranges = [];
      while (i < body.length && body[i] !== "]") {
        const lo = body[i] === "\\" ? escape() : body[i++];
        if (body[i] === "-" && body[i + 1] !== "]" && i + 1 < body.length) { i++; const hi = body[i] === "\\" ? escape() : body[i++]; ranges.push([lo, hi]); } else ranges.push([lo, lo]);
      }
      if (body[i] !== "]") fail("a class is not closed");
      i++;
      return { t: "class", negate, ranges };
    }
    if (c === ".") { i++; return { t: "any" }; }
    if (c === "(") { i++; const e = choice(); skip(); if (body[i] !== ")") fail("a ( is not closed"); i++; return e; }
    const m = NAME.exec(body.slice(i));
    if (m) { i += m[0].length; return { t: "ref", name: m[0] }; }
    return fail(c === undefined ? "the rule ends where an expression should be" : `unexpected ${JSON.stringify(c)}`);
  };
  const e = choice();
  skip();
  if (i < body.length) fail(`unexpected ${JSON.stringify(body[i])}`);
  return e;
}

/** The most terminal tests one parse may make before it is called too much work. */
export const BUDGET = 3_000_000;
/** The deepest chain of rule calls one parse may make. */
export const MAX_DEPTH = 1000;

/**
 * Runs the grammar's first rule over `src`. A node is { rule, from, to, kids }. On failure `at` is the farthest index at
 * which a literal, class or `.` was tried and failed (not counting what a predicate tried), and `expected` what it wanted.
 * @param {Map<string, any>} rules @param {string} src
 */
export function parse(rules, src) {
  const start = rules.keys().next().value;
  const memo = new Map();
  const active = new Set();
  let far = 0, expected = new Set(), quiet = 0, work = 0;
  const miss = (pos, what) => {
    if (quiet === 0) { if (pos > far) { far = pos; expected = new Set(); } if (pos === far) expected.add(what); }
    return null;
  };
  const tick = () => { if (++work > BUDGET) throw new GrammarError("the parse needed too much work (more than a few million steps)"); };
  /** @returns {{ end: number, kids: any[] } | null} */
  const run = (e, pos) => {
    switch (e.t) {
      case "lit": tick(); return src.startsWith(e.text, pos) ? { end: pos + e.text.length, kids: [] } : miss(pos, JSON.stringify(e.text));
      case "any": tick(); return pos < src.length ? { end: pos + 1, kids: [] } : miss(pos, "any character");
      case "class": {
        tick();
        const ch = src[pos];
        const inside = ch !== undefined && e.ranges.some(([lo, hi]) => ch >= lo && ch <= hi);
        return ch !== undefined && inside !== e.negate ? { end: pos + 1, kids: [] } : miss(pos, `${e.negate ? "[^" : "["}${e.ranges.map(([a, b]) => (a === b ? a : `${a}-${b}`)).join("")}]`);
      }
      case "ref": return call(e.name, pos);
      case "seq": {
        let at = pos; const kids = [];
        for (const k of e.items) { const r = run(k, at); if (!r) return null; at = r.end; kids.push(...r.kids); }
        return { end: at, kids };
      }
      case "choice": for (const k of e.items) { const r = run(k, pos); if (r) return r; } return null;
      case "opt": return run(e.item, pos) ?? { end: pos, kids: [] };
      case "star": case "plus": {
        let at = pos; const kids = []; let n = 0;
        for (;;) {
          const r = run(e.item, at);
          if (!r) break;
          n++;
          const empty = r.end === at;
          at = r.end;
          kids.push(...r.kids);
          if (empty) break;
        }
        return e.t === "plus" && n === 0 ? null : { end: at, kids };
      }
      case "and": case "not": {
        quiet++;
        const r = run(e.item, pos);
        quiet--;
        return (r !== null) === (e.t === "and") ? { end: pos, kids: [] } : null;
      }
      default: throw new GrammarError(`unknown expression ${e.t}`);
    }
  };
  let depth = 0;
  const call = (name, pos) => {
    const key = `${name}@${pos}`;
    if (memo.has(key)) return memo.get(key);
    if (active.has(key)) throw new GrammarError(`the rule ${name} is left-recursive: it calls itself at one position without consuming text`);
    // a bound the stack never reaches first: running out of stack would fail at a depth that varies from run to run
    if (depth >= MAX_DEPTH) throw new GrammarError(`the parse nested more than ${MAX_DEPTH} rules deep`);
    active.add(key);
    depth++;
    const r = run(rules.get(name), pos);
    depth--;
    active.delete(key);
    // a rule named with a leading underscore is silent: it leaves no node, and its children go to its caller
    const out = r && (name.startsWith("_") ? r : { end: r.end, kids: [{ rule: name, from: pos, to: r.end, kids: r.kids }] });
    memo.set(key, out);
    return out;
  };
  const r = call(start, 0);
  if (r && r.end === src.length) return { ok: true, node: r.kids[0], at: -1, expected: [] };
  const at = Math.max(far, r ? r.end : 0);
  return { ok: false, node: null, at, expected: at === far ? [...expected] : [] };
}

/** An index as 1-based { line, column }, in characters. @param {string} src @param {number} at */
export function place(src, at) {
  const before = src.slice(0, at).split("\n");
  return { line: before.length, column: before[before.length - 1].length + 1 };
}

// The checker's own definition of task P's language, in plain JavaScript (the checker may use string methods; a leg
// may not). docs/p/task.md states the same language in words; this decides what the answer to a source is.
// Columns count UTF-16 code units, lines count "\n".

/** @typedef {{ parsed: false, line: number, column: number, offending: string } | { parsed: true, ok: true, value: number } | { parsed: true, ok: false, message: RegExp }} Answer */

/**
 * @param {string} src
 * @returns {Answer}
 */
export function oracleP(src) {
  /** @type {Array<{ kind: string, s: number, e: number, text: string, v?: number }>} */
  const toks = [];
  let i = 0;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    if (c === " " || c === "\t" || c === "\r") i++;
    else if (c === "#") { while (i < n && src[i] !== "\n") i++; }
    else if (c === "\n" || c === ";") { toks.push({ kind: "sep", s: i, e: i + 1, text: c }); i++; }
    else if (/[0-9]/.test(c)) {
      let j = i;
      while (j < n && /[0-9]/.test(src[j])) j++;
      if (src[j] === "." && /[0-9]/.test(src[j + 1] ?? "")) { j++; while (j < n && /[0-9]/.test(src[j])) j++; }
      toks.push({ kind: "num", s: i, e: j, text: src.slice(i, j), v: Number(src.slice(i, j)) });
      i = j;
    } else if (/[A-Za-z_]/.test(c)) {
      let j = i;
      while (j < n && /[A-Za-z0-9_]/.test(src[j])) j++;
      toks.push({ kind: "name", s: i, e: j, text: src.slice(i, j) });
      i = j;
    } else if ("+-*/^()=".includes(c)) { toks.push({ kind: "op", s: i, e: i + 1, text: c }); i++; }
    else { const w = String.fromCodePoint(src.codePointAt(i) ?? 0).length; toks.push({ kind: "bad", s: i, e: i + w, text: src.slice(i, i + w) }); i += w; }
  }
  toks.push({ kind: "end", s: n, e: n, text: "" });

  let p = 0;
  const failure = { at: -1, set: false };
  const fail = () => { if (!failure.set) { failure.set = true; failure.at = p; } return 0; };
  const isOp = (/** @type {string} */ o) => toks[p].kind === "op" && toks[p].text === o;
  /** @returns {any} */
  const atom = () => {
    const t = toks[p];
    if (t.kind === "num") { p++; return { k: "num", v: t.v }; }
    if (t.kind === "name") { p++; return { k: "name", name: t.text }; }
    if (isOp("(")) {
      p++;
      const inner = expr(1);
      if (failure.set) return inner;
      if (!isOp(")")) { fail(); return inner; }
      p++;
      return inner;
    }
    fail();
    return { k: "fail" };
  };
  /** @returns {any} */
  const unary = () => {
    if (isOp("-")) { p++; const a = unary(); return failure.set ? a : { k: "neg", a }; }
    const base = atom();
    if (failure.set) return base;
    if (isOp("^")) { p++; const b = unary(); return failure.set ? b : { k: "bin", op: "^", a: base, b }; }
    return base;
  };
  const precOf = () => (toks[p].kind !== "op" ? 0 : "+-".includes(toks[p].text) ? 1 : "*/".includes(toks[p].text) ? 2 : 0);
  /** @param {number} min @returns {any} */
  const expr = (min) => {
    let left = unary();
    while (!failure.set && precOf() >= min && precOf() > 0) {
      const pr = precOf();
      const op = toks[p].text;
      p++;
      const b = expr(pr + 1);
      if (!failure.set) left = { k: "bin", op, a: left, b };
    }
    return left;
  };
  /** @type {any[]} */
  const stmts = [];
  const skip = () => { while (toks[p].kind === "sep") p++; };
  skip();
  while (!failure.set && toks[p].kind !== "end") {
    if (toks[p].kind === "name" && toks[p].text === "let") {
      p++;
      if (toks[p].kind !== "name") { fail(); break; }
      const name = toks[p].text;
      p++;
      if (!isOp("=")) { fail(); break; }
      p++;
      const a = expr(1);
      if (failure.set) break;
      stmts.push({ k: "let", name, a });
    } else {
      const a = expr(1);
      if (failure.set) break;
      stmts.push(a);
    }
    if (toks[p].kind === "sep") skip();
    else if (toks[p].kind !== "end") fail();
  }
  if (!failure.set && (stmts.length === 0 || stmts[stmts.length - 1].k === "let")) { p = toks.length - 1; fail(); }
  if (failure.set) {
    const t = toks[failure.at];
    const before = src.slice(0, t.s);
    const line = before.split("\n").length;
    return { parsed: false, line, column: t.s - (before.lastIndexOf("\n") + 1) + 1, offending: t.kind === "bad" || t.kind === "end" ? (t.kind === "bad" ? t.text : "") : "" };
  }
  /** @type {Map<string, number>} */
  const env = new Map();
  /** @param {any} nd @returns {number} */
  const ev = (nd) => {
    switch (nd.k) {
      case "num": return nd.v;
      case "name": { if (!env.has(nd.name)) throw new EvalFail(`undefined name ${nd.name}`, new RegExp(nd.name)); return /** @type {number} */ (env.get(nd.name)); }
      case "neg": return -ev(nd.a);
      case "let": { const v = ev(nd.a); env.set(nd.name, v); return v; }
      default: {
        const l = ev(nd.a);
        const r = ev(nd.b);
        if (nd.op === "+") return l + r;
        if (nd.op === "-") return l - r;
        if (nd.op === "*") return l * r;
        if (nd.op === "/") { if (r === 0) throw new EvalFail("division by zero", /zero/i); return l / r; }
        return l ** r;
      }
    }
  };
  try {
    let v = 0;
    for (const s of stmts) v = ev(s);
    return { parsed: true, ok: true, value: v };
  } catch (e) {
    if (e instanceof EvalFail) return { parsed: true, ok: false, message: e.pattern };
    throw e;
  }
}

class EvalFail extends Error {
  /** @param {string} m @param {RegExp} pattern */
  constructor(m, pattern) { super(m); this.pattern = pattern; }
}

// @ts-nocheck
import { workbench, page } from "kit/workbench";
import { exprlang } from "exprlang";

// The reference solution of task P: a tokenizer, a precedence-climbing parser building an arena AST, and a loop that
// evaluates the arena in index order (children precede their parents), so evaluation never recurses. Kept ONLY under
// test/fixtures: the checker's tests use it to prove a correct leg passes.
const T_NUM = 1;
const T_NAME = 2;
const T_OP = 3;
const T_SEP = 4;
const T_END = 5;
const T_BAD = 6;
const N_NUM = 1;
const N_NAME = 2;
const N_NEG = 3;
const N_BIN = 4;
const N_LET = 5;
const MAX_DEPTH = 105;

function at(cs, i) { return cs[i] ?? 0; }
function isDigit(c) { return c >= 48 && c <= 57; }
function isAlpha(c) { return (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 95; }
function isHigh(c) { return c >= 55296 && c <= 56319; }
function isLow(c) { return c >= 56320 && c <= 57343; }

function tokenize(cs, toks) {
  const n = cs.length;
  let i = at(cs, 0) === 65279 ? 1 : 0;
  while (i < n) {
    const c = at(cs, i);
    if (c === 32 || c === 9 || c === 13) {
      i = i + 1;
    } else if (c === 35) {
      while (i < n && at(cs, i) !== 10) { i = i + 1; }
    } else if (c === 10 || c === 59) {
      toks.push({ kind: T_SEP, s: i, e: i + 1, v: 0 });
      i = i + 1;
    } else if (isDigit(c)) {
      let j = i;
      let m = 0;
      let k = 0;
      while (j < n && isDigit(at(cs, j))) { m = m * 10 + (at(cs, j) - 48); j = j + 1; }
      if (at(cs, j) === 46 && isDigit(at(cs, j + 1))) {
        j = j + 1;
        while (j < n && isDigit(at(cs, j))) { m = m * 10 + (at(cs, j) - 48); k = k + 1; j = j + 1; }
      }
      toks.push({ kind: T_NUM, s: i, e: j, v: m / 10 ** k });
      i = j;
    } else if (isAlpha(c)) {
      let j = i;
      while (j < n && (isAlpha(at(cs, j)) || isDigit(at(cs, j)))) { j = j + 1; }
      toks.push({ kind: T_NAME, s: i, e: j, v: 0 });
      i = j;
    } else if (c === 43 || c === 45 || c === 42 || c === 47 || c === 94 || c === 40 || c === 41 || c === 61) {
      toks.push({ kind: T_OP, s: i, e: i + 1, v: c });
      i = i + 1;
    } else {
      const width = isHigh(c) && isLow(at(cs, i + 1)) ? 2 : 1;
      toks.push({ kind: T_BAD, s: i, e: i + width, v: 0 });
      i = i + width;
    }
  }
  toks.push({ kind: T_END, s: n, e: n, v: 0 });
}

// ps: [position, depth, failed, error token]
function fail(ps) {
  if (at(ps, 2) === 0) { ps[2] = 1; ps[3] = at(ps, 0); }
  return 0;
}
function isOp(toks, ps, code) {
  const t = toks[at(ps, 0)];
  return t != null && t.kind === T_OP && t.v === code;
}
function prec(toks, ps) {
  const t = toks[at(ps, 0)];
  if (t == null || t.kind !== T_OP) return 0;
  if (t.v === 43 || t.v === 45) return 1;
  if (t.v === 42 || t.v === 47) return 2;
  return 0;
}
function opCode(toks, ps) {
  const t = toks[at(ps, 0)];
  if (t == null) return 0;
  return t.v;
}

function atom(toks, nodes, ps) {
  const t = toks[at(ps, 0)];
  if (t == null) return fail(ps);
  if (t.kind === T_NUM) {
    ps[0] = at(ps, 0) + 1;
    nodes.push({ kind: N_NUM, a: 0, b: 0, c: 0, v: t.v });
    return nodes.length - 1;
  }
  if (t.kind === T_NAME) {
    ps[0] = at(ps, 0) + 1;
    nodes.push({ kind: N_NAME, a: t.s, b: t.e, c: 0, v: 0 });
    return nodes.length - 1;
  }
  if (t.kind === T_OP && t.v === 40) {
    ps[0] = at(ps, 0) + 1;
    const inner = expr(toks, nodes, ps, 1);
    if (at(ps, 2) !== 0) return 0;
    if (!isOp(toks, ps, 41)) return fail(ps);
    ps[0] = at(ps, 0) + 1;
    return inner;
  }
  return fail(ps);
}

function unary(toks, nodes, ps) {
  if (isOp(toks, ps, 45)) {
    ps[0] = at(ps, 0) + 1;
    const operand = unary(toks, nodes, ps);
    if (at(ps, 2) !== 0) return 0;
    nodes.push({ kind: N_NEG, a: 0, b: operand, c: 0, v: 0 });
    return nodes.length - 1;
  }
  const base = atom(toks, nodes, ps);
  if (at(ps, 2) !== 0) return 0;
  if (isOp(toks, ps, 94)) {
    ps[0] = at(ps, 0) + 1;
    const power = unary(toks, nodes, ps);
    if (at(ps, 2) !== 0) return 0;
    nodes.push({ kind: N_BIN, a: 94, b: base, c: power, v: 0 });
    return nodes.length - 1;
  }
  return base;
}

function expr(toks, nodes, ps, minPrec) {
  ps[1] = at(ps, 1) + 1;
  if (at(ps, 1) > MAX_DEPTH) return fail(ps);
  let left = unary(toks, nodes, ps);
  while (at(ps, 2) === 0 && prec(toks, ps) >= minPrec && prec(toks, ps) > 0) {
    const p = prec(toks, ps);
    const op = opCode(toks, ps);
    ps[0] = at(ps, 0) + 1;
    const right = expr(toks, nodes, ps, p + 1);
    if (at(ps, 2) === 0) {
      nodes.push({ kind: N_BIN, a: op, b: left, c: right, v: 0 });
      left = nodes.length - 1;
    }
  }
  ps[1] = at(ps, 1) - 1;
  return left;
}

function statement(cs, toks, nodes, ps) {
  const t = toks[at(ps, 0)];
  if (t != null && t.kind === T_NAME && fromUtf16Codes(cs, t.s, t.e) === "let") {
    ps[0] = at(ps, 0) + 1;
    const nameTok = toks[at(ps, 0)];
    if (nameTok == null || nameTok.kind !== T_NAME) return fail(ps);
    ps[0] = at(ps, 0) + 1;
    if (!isOp(toks, ps, 61)) return fail(ps);
    ps[0] = at(ps, 0) + 1;
    const e = expr(toks, nodes, ps, 1);
    if (at(ps, 2) !== 0) return 0;
    nodes.push({ kind: N_LET, a: nameTok.s, b: nameTok.e, c: e, v: 0 });
    return nodes.length - 1;
  }
  return expr(toks, nodes, ps, 1);
}

function kindAt(toks, ps) {
  const t = toks[at(ps, 0)];
  if (t == null) return 0;
  return t.kind;
}

function skipSeps(toks, ps) {
  while (kindAt(toks, ps) === T_SEP) {
    ps[0] = at(ps, 0) + 1;
  }
}

function describe(cs, toks, ps) {
  const t = toks[at(ps, 3)];
  if (t == null || t.kind === T_END) return "unexpected end of input";
  return "unexpected " + fromUtf16Codes(cs, t.s, t.e);
}

function position(cs, offset) {
  let line = 1;
  let start = 0;
  for (let i = 0; i < offset && i < cs.length; i++) {
    if (at(cs, i) === 10) { line = line + 1; start = i + 1; }
  }
  return [line, offset - start + 1];
}

function evaluate(cs, nodes, last) {
  const failed0 = fromUtf16Codes(cs, 0, 0);
  const vals = [];
  vals.push(0);
  const names = [];
  names.push(failed0);
  const envVals = [];
  envVals.push(0);
  let failed = failed0;
  for (let i = 1; i < nodes.length; i++) {
    const nd = nodes[i];
    let v = 0;
    if (failed === failed0) {
      if (nd.kind === N_NUM) v = nd.v;
      else if (nd.kind === N_NAME) {
        const name = fromUtf16Codes(cs, nd.a, nd.b);
        let found = false;
        for (let k = names.length - 1; k >= 1; k--) {
          if (!found && names[k] === name) { found = true; v = envVals[k] ?? 0; }
        }
        if (!found) failed = "undefined name " + name;
      } else if (nd.kind === N_NEG) v = -(vals[nd.b] ?? 0);
      else if (nd.kind === N_LET) {
        v = vals[nd.c] ?? 0;
        names.push(fromUtf16Codes(cs, nd.a, nd.b));
        envVals.push(v);
      } else if (nd.kind === N_BIN) {
        const l = vals[nd.b] ?? 0;
        const r = vals[nd.c] ?? 0;
        if (nd.a === 43) v = l + r;
        else if (nd.a === 45) v = l - r;
        else if (nd.a === 42) v = l * r;
        else if (nd.a === 47) { if (r === 0) failed = "division by zero"; else v = l / r; }
        else v = l ** r;
      }
    }
    vals.push(v);
  }
  return { value: vals[last] ?? 0, message: failed };
}

export default () => {
  const lang = exprlang("sandbox")
    .run((src) => {
      const cs = src.utf16Codes();
      const toks = [];
      toks.push({ kind: 0, s: 0, e: 0, v: 0 });
      tokenize(cs, toks);
      const nodes = [];
      nodes.push({ kind: 0, a: 0, b: 0, c: 0, v: 0 });
      const ps = [];
      ps.push(1);
      ps.push(0);
      ps.push(0);
      ps.push(0);
      let last = 0;
      skipSeps(toks, ps);
      while (at(ps, 2) === 0 && kindAt(toks, ps) !== T_END) {
        last = statement(cs, toks, nodes, ps);
        if (at(ps, 2) === 0) {
          if (kindAt(toks, ps) === T_SEP) { skipSeps(toks, ps); }
          else if (kindAt(toks, ps) !== T_END) { fail(ps); }
        }
      }
      if (at(ps, 2) === 0) {
        const l = nodes[last];
        if (last === 0 || l == null || l.kind === N_LET) { ps[0] = toks.length - 1; fail(ps); }
      }
      if (at(ps, 2) !== 0) {
        const t = toks[at(ps, 3)];
        const where = position(cs, t == null ? cs.length : t.s);
        return { parsed: false, ok: false, value: 0, line: where[0], column: where[1], message: describe(cs, toks, ps) };
      }
      const r = evaluate(cs, nodes, last);
      return { parsed: true, ok: r.message === "", value: r.message === "" ? r.value : 0, line: 0, column: 0, message: r.message };
    });
  return workbench("playground").part(lang)
    .wire(page.out.source, lang.in.source)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 1, cell: "controls" },
      { share: 1, cell: { tabs: [lang.view.result] } },
    ] });
};

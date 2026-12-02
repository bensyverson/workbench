// @ts-nocheck
import { workbench, page } from "kit/workbench";
import { exprlang } from "exprlang";

// Token kinds: 0 end, 1 number, 2 name, 3 let, 4 +, 5 -, 6 *, 7 /, 8 ^, 9 (, 10 ), 11 =, 12 newline, 13 bad char, 14 ;
// Node kinds (an arena; children are indices into the same list): 4..8 binary (same codes as the operators),
// 20 unary minus, 30 number, 31 name, 32 let.

function at(codes, i) {
  return codes[i] ?? 0;
}
function isDigit(c) {
  return c >= 48 && c <= 57;
}
function isNameStart(c) {
  return (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 95;
}

function lex(codes, toks) {
  const n = codes.length;
  let i = 0;
  let line = 1;
  let ls = 0;
  while (i < n) {
    const c = at(codes, i);
    if (c === 32 || c === 9 || c === 13) {
      i++;
    } else if (c === 10) {
      toks.push({ kind: 12, num: 0, start: i, end: i + 1, line: line, col: i - ls + 1 });
      i++;
      line++;
      ls = i;
    } else if (c === 35) {
      while (i < n && at(codes, i) !== 10) {
        i++;
      }
    } else if (isDigit(c)) {
      const s = i;
      let m = 0;
      let fd = 0;
      while (i < n && isDigit(at(codes, i))) {
        m = m * 10 + (at(codes, i) - 48);
        i++;
      }
      if (at(codes, i) === 46 && isDigit(at(codes, i + 1))) {
        i++;
        while (i < n && isDigit(at(codes, i))) {
          m = m * 10 + (at(codes, i) - 48);
          fd++;
          i++;
        }
      }
      toks.push({ kind: 1, num: m / 10 ** fd, start: s, end: i, line: line, col: s - ls + 1 });
    } else if (isNameStart(c)) {
      const s = i;
      while (i < n && (isNameStart(at(codes, i)) || isDigit(at(codes, i)))) {
        i++;
      }
      const isLet = i - s === 3 && c === 108 && at(codes, s + 1) === 101 && at(codes, s + 2) === 116;
      toks.push({ kind: isLet ? 3 : 2, num: 0, start: s, end: i, line: line, col: s - ls + 1 });
    } else {
      let kind = 13;
      let w = 1;
      if (c === 43) kind = 4;
      else if (c === 45) kind = 5;
      else if (c === 42) kind = 6;
      else if (c === 47) kind = 7;
      else if (c === 94) kind = 8;
      else if (c === 40) kind = 9;
      else if (c === 41) kind = 10;
      else if (c === 61) kind = 11;
      else if (c === 59) kind = 14;
      else if (c >= 55296 && c <= 56319 && at(codes, i + 1) >= 56320 && at(codes, i + 1) <= 57343) w = 2;
      toks.push({ kind: kind, num: 0, start: i, end: i + w, line: line, col: i - ls + 1 });
      i += w;
    }
  }
  toks.push({ kind: 0, num: 0, start: n, end: n, line: line, col: n - ls + 1 });
}

function prec(op) {
  if (op === 4 || op === 5) return 1;
  if (op === 6 || op === 7) return 2;
  if (op === 20) return 3;
  return 4;
}

function kindAt(toks, t) {
  const tk = toks[t];
  if (tk == null) return 0;
  return tk.kind;
}

// pops the top operator and builds its node
function reduce(ops, vs, nodes) {
  const op = ops[ops.length - 1] ?? 0;
  ops.pop();
  if (op === 20) {
    const a = vs[vs.length - 1] ?? 0;
    vs.pop();
    nodes.push({ kind: 20, a: a, b: 0, val: 0, name: "" });
  } else {
    const b = vs[vs.length - 1] ?? 0;
    vs.pop();
    const a = vs[vs.length - 1] ?? 0;
    vs.pop();
    nodes.push({ kind: op, a: a, b: b, val: 0, name: "" });
  }
  vs.push(nodes.length - 1);
}

function topOp(ops) {
  return ops[ops.length - 1] ?? -1;
}

function tokText(codes, toks, t) {
  const tk = toks[t];
  if (tk == null) return fromUtf16Codes(codes, 0, 0);
  return fromUtf16Codes(codes, tk.start, tk.end);
}

// returns the index of the token of the first syntax error, or -1
function parse(codes, toks, nodes) {
  const ops = [0];
  ops.pop();
  const vs = [0];
  vs.pop();
  let t = 0;
  let err = -1;
  let state = 0; // 0 statement start, 1 name after let, 2 '=', 3 operand, 4 operator
  let isLet = false;
  let letTok = 0;
  let lastExpr = false;
  let done = false;
  while (!done) {
    const k = kindAt(toks, t);
    if (state === 0) {
      if (k === 12 || k === 14) {
        t++;
      } else if (k === 0) {
        if (!lastExpr) err = t;
        done = true;
      } else if (k === 3) {
        isLet = true;
        state = 1;
        t++;
      } else {
        isLet = false;
        state = 3;
      }
    } else if (state === 1) {
      if (k === 2) {
        letTok = t;
        state = 2;
        t++;
      } else {
        err = t;
        done = true;
      }
    } else if (state === 2) {
      if (k === 11) {
        state = 3;
        t++;
      } else {
        err = t;
        done = true;
      }
    } else if (state === 3) {
      if (k === 1) {
        const tk = toks[t];
        nodes.push({ kind: 30, a: 0, b: 0, val: tk == null ? 0 : tk.num, name: "" });
        vs.push(nodes.length - 1);
        state = 4;
        t++;
      } else if (k === 2) {
        nodes.push({ kind: 31, a: 0, b: 0, val: 0, name: tokText(codes, toks, t) });
        vs.push(nodes.length - 1);
        state = 4;
        t++;
      } else if (k === 5) {
        ops.push(20);
        t++;
      } else if (k === 9) {
        ops.push(21);
        t++;
      } else {
        err = t;
        done = true;
      }
    } else {
      if (k >= 4 && k <= 8) {
        const p = prec(k);
        while (topOp(ops) >= 0 && topOp(ops) !== 21 && (prec(topOp(ops)) > p || (prec(topOp(ops)) === p && p !== 4))) {
          reduce(ops, vs, nodes);
        }
        ops.push(k);
        state = 3;
        t++;
      } else if (k === 10) {
        while (topOp(ops) >= 0 && topOp(ops) !== 21) {
          reduce(ops, vs, nodes);
        }
        if (topOp(ops) < 0) {
          err = t;
          done = true;
        } else {
          ops.pop();
          t++;
        }
      } else if (k === 12 || k === 14 || k === 0) {
        while (topOp(ops) >= 0 && topOp(ops) !== 21) {
          reduce(ops, vs, nodes);
        }
        if (topOp(ops) >= 0) {
          err = t;
          done = true;
        } else {
          const root = vs[vs.length - 1] ?? 0;
          vs.pop();
          if (isLet) {
            nodes.push({ kind: 32, a: root, b: 0, val: 0, name: tokText(codes, toks, letTok) });
          }
          lastExpr = !isLet;
          state = 0;
        }
      } else {
        err = t;
        done = true;
      }
    }
  }
  return err;
}

// evaluates every node in order (children come before parents); returns the index of the failing node, or -1
function evalAll(nodes, vals) {
  const names = [];
  const bound = [];
  for (let i = 0; i < nodes.length; i++) {
    const nd = nodes[i];
    const k = nd.kind;
    let v = 0;
    if (k === 30) {
      v = nd.val;
    } else if (k === 31) {
      let found = -1;
      for (let j = names.length - 1; j >= 0; j--) {
        if ((names[j] ?? "") === nd.name) {
          found = j;
          break;
        }
      }
      if (found < 0) return i;
      v = bound[found] ?? 0;
    } else if (k === 32) {
      v = vals[nd.a] ?? 0;
      names.push(nd.name);
      bound.push(v);
    } else if (k === 20) {
      v = -(vals[nd.a] ?? 0);
    } else {
      const a = vals[nd.a] ?? 0;
      const b = vals[nd.b] ?? 0;
      if (k === 4) v = a + b;
      else if (k === 5) v = a - b;
      else if (k === 6) v = a * b;
      else if (k === 7) {
        if (b === 0) return i;
        v = a / b;
      } else v = a ** b;
    }
    vals.push(v);
  }
  return -1;
}

function runSrc(src) {
  const codes = src.utf16Codes();
  const toks = [];
  lex(codes, toks);
  const nodes = [];
  const err = parse(codes, toks, nodes);
  let parsed = false;
  let ok = false;
  let value = 0;
  let line = 0;
  let column = 0;
  let message = fromUtf16Codes(codes, 0, 0);
  if (err >= 0) {
    const tk = toks[err];
    if (tk != null) {
      line = tk.line;
      column = tk.col;
      if (tk.kind === 0) message = "unexpected end of input";
      else if (tk.kind === 12) message = "unexpected newline";
      else if (tk.kind === 13) message = "unexpected character " + fromUtf16Codes(codes, tk.start, tk.end);
      else message = "unexpected " + fromUtf16Codes(codes, tk.start, tk.end);
    }
  } else {
    parsed = true;
    const vals = [0];
    vals.pop();
    const bad = evalAll(nodes, vals);
    if (bad < 0) {
      ok = true;
      value = vals[vals.length - 1] ?? 0;
    } else {
      const nd = nodes[bad];
      if (nd != null) {
        if (nd.kind === 31) message = "undefined name " + nd.name;
        else message = "division by zero";
      }
    }
  }
  return { parsed: parsed, ok: ok, value: value, line: line, column: column, message: message };
}

export default () => {
  const lang = exprlang("sandbox").run((src) => runSrc(src));
  return workbench("playground").part(lang)
    .wire(page.out.source, lang.in.source)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 1, cell: "controls" },
      { share: 1, cell: { tabs: [lang.view.result] } },
    ] });
};

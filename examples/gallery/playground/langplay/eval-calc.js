// Evaluates the tree a grammar made of a calculator program, and lists its stack code. It reads nodes
// by rule name: Program, Stmt, Let, Fn, Params, Expr, Sum, Term, Unary, Power, Exponent, Atom, Parens,
// Call, Args, AddOp, MulOp, Number, Name.
import { Fail, fail, guarded, line } from "./evalkit.js";
import { compileCalc } from "./calc-code.js";

export function evaluateCalc(root, text) {
  return guarded((lines) => {
    const value = run(root, text);
    lines.push(line("value", `value = ${value}`));
    lines.push(line("head", "stack-machine code the tree compiles to"));
    try {
      for (const l of compileCalc(root, text)) lines.push(line("code", l));
    } catch (err) {
      if (!(err instanceof Fail) && !(err instanceof RangeError)) throw err;
      lines.push(line("dim", `(no stack code: ${err instanceof Fail ? err.message : "nested too deeply"})`));
    }
    return value;
  });
}

function run(root, text) {
  const src = (n) => text.slice(n.s, n.e);
  const kid = (n, ...names) => n.k.find((x) => names.includes(x.r));
  const kids = (n, ...names) => n.k.filter((x) => names.includes(x.r));
  const vars = new Map();
  const funcs = new Map();
  let steps = 0;
  const BUILTIN = new Set(["sqrt", "min", "max"]);

  function ev(n, scope, depth) {
    if (++steps > 200000) fail("the program needs too much work to evaluate");
    if (depth > 120) fail("function calls nest too deeply (a function that calls itself never ends)");
    switch (n.r) {
      case "Expr": return ev(need(n, "Sum"), scope, depth);
      case "Sum": case "Term": {
        const parts = kids(n, n.r === "Sum" ? "Term" : "Unary", n.r === "Sum" ? "AddOp" : "MulOp");
        let acc = ev(parts[0], scope, depth);
        for (let i = 1; i + 1 < parts.length; i += 2) {
          const op = src(parts[i]);
          const r = ev(parts[i + 1], scope, depth);
          if (op === "+") acc += r;
          else if (op === "-") acc -= r;
          else if (op === "*") acc *= r;
          else { if (r === 0) fail("division by zero"); acc /= r; }
        }
        return acc;
      }
      case "Unary": {
        if (src(n).trimStart().startsWith("-")) return -ev(need(n, "Unary"), scope, depth);
        return ev(need(n, "Power"), scope, depth);
      }
      case "Power": {
        const base = ev(need(n, "Atom"), scope, depth);
        const ex = kid(n, "Exponent");
        return ex ? Math.pow(base, ev(ex, scope, depth)) : base;
      }
      case "Exponent": {
        if (src(n).trimStart().startsWith("-")) return -ev(need(n, "Exponent"), scope, depth);
        return ev(need(n, "Power"), scope, depth);
      }
      case "Atom": return ev(need(n, "Number", "Call", "Name", "Parens"), scope, depth);
      case "Parens": return ev(need(n, "Expr"), scope, depth);
      case "Number": return Number(src(n));
      case "Name": {
        const name = src(n);
        if (scope.has(name)) return scope.get(name);
        if (funcs.has(name) || BUILTIN.has(name)) fail(`'${name}' is a function, not a number`);
        fail(`undefined name '${name}'`);
        return 0;
      }
      case "Call": {
        const name = src(need(n, "Name"));
        const argsNode = kid(n, "Args");
        const args = argsNode ? kids(argsNode, "Expr").map((a) => ev(a, scope, depth)) : [];
        if (funcs.has(name)) {
          const f = funcs.get(name);
          if (args.length !== f.params.length) fail(`'${name}' takes ${f.params.length} argument${f.params.length === 1 ? "" : "s"}, but was called with ${args.length}`);
          const inner = new Map(vars);
          f.params.forEach((p, i) => inner.set(p, args[i]));
          return ev(f.body, inner, depth + 1);
        }
        if (scope.has(name)) fail(`'${name}' is a number, not a function`);
        if (name === "sqrt") {
          if (args.length !== 1) fail(`'sqrt' takes 1 argument, but was called with ${args.length}`);
          return Math.sqrt(args[0]);
        }
        if (name === "min" || name === "max") {
          if (args.length < 2) fail(`'${name}' takes at least 2 arguments, but was called with ${args.length}`);
          return name === "min" ? Math.min(...args) : Math.max(...args);
        }
        fail(`undefined function '${name}'`);
        return 0;
      }
      default:
        fail(`the evaluator does not know what to do with a '${n.r}' node`);
        return 0;
    }
  }
  function need(n, ...names) {
    const k = kid(n, ...names);
    if (!k) fail(`a '${n.r}' node has no ${names.join(" or ")} inside it`);
    return k;
  }

  if (root.r !== "Program") fail(`the evaluator reads trees whose start rule is named Program; this grammar starts at '${root.r}'`);
  const stmts = kids(root, "Stmt");
  if (stmts.length === 0) fail("the program has no statements");
  let value = 0;
  stmts.forEach((st, i) => {
    const inner = need(st, "Let", "Fn", "Expr");
    const last = i === stmts.length - 1;
    if (inner.r === "Let") {
      const name = src(need(inner, "Name"));
      vars.set(name, ev(need(inner, "Expr"), vars, 0));
      if (last) fail("the last statement must be an expression, not a let");
    } else if (inner.r === "Fn") {
      const name = src(need(inner, "Name"));
      const params = kids(need(inner, "Params"), "Name").map(src);
      if (new Set(params).size !== params.length) fail(`the function '${name}' has two parameters with one name`);
      funcs.set(name, { params, body: need(inner, "Expr") });
      if (last) fail("the last statement must be an expression, not a function definition");
    } else {
      value = ev(inner, vars, 0);
    }
  });
  if (!Number.isFinite(value)) fail("the result is not a finite number");
  return value === 0 ? 0 : value;
}

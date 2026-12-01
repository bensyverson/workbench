// @ts-nocheck
// Evaluates the parse tree the default grammar makes. A tree of rules it does not know is an EvalError, never a throw
// of another kind: the person may have edited the grammar.

export class EvalError extends Error {}

const BUILTINS = {
  sqrt: { arity: [1, 1], fn: (a) => Math.sqrt(a) },
  min: { arity: [2, 99], fn: (...a) => Math.min(...a) },
  max: { arity: [2, 99], fn: (...a) => Math.max(...a) },
};
const DEPTH = 100;

/** @param {any} root a `program` node @param {string} src @returns {number} */
export function evaluate(root, src) {
  const text = (n) => src.slice(n.from, n.to);
  const kid = (n, rule) => n.kids.find((k) => k.rule === rule);
  const vars = new Map();
  const fns = new Map();
  const ev = (n, env, depth) => {
    if (depth > DEPTH) throw new EvalError("calls nest too deep");
    switch (n.rule) {
      case "expr": return ev(n.kids[0], env, depth);
      case "sum": case "prod": {
        let acc = ev(n.kids[0], env, depth);
        for (let i = 1; i < n.kids.length; i += 2) {
          const op = text(n.kids[i]);
          const b = ev(n.kids[i + 1], env, depth);
          if (op === "/" && b === 0) throw new EvalError("division by zero");
          acc = op === "+" ? acc + b : op === "-" ? acc - b : op === "*" ? acc * b : acc / b;
        }
        return acc;
      }
      case "unary": return text(n).startsWith("-") ? -ev(n.kids[0], env, depth) : ev(n.kids[0], env, depth);
      case "power": return n.kids.length === 2 ? ev(n.kids[0], env, depth) ** ev(n.kids[1], env, depth) : ev(n.kids[0], env, depth);
      case "atom": return ev(n.kids[0], env, depth);
      case "number": return Number(text(n));
      case "name": {
        const v = env.has(text(n)) ? env.get(text(n)) : vars.get(text(n));
        if (v === undefined) throw new EvalError(`${text(n)} is not defined`);
        return v;
      }
      case "call": {
        const name = text(n.kids[0]);
        const args = (kid(n, "args")?.kids ?? []).map((a) => ev(a, env, depth));
        const user = fns.get(name);
        if (user) {
          if (args.length !== user.params.length) throw new EvalError(`${name} takes ${user.params.length} arguments, not ${args.length}`);
          return ev(user.body, new Map(user.params.map((p, i) => [p, args[i]])), depth + 1);
        }
        const b = BUILTINS[name];
        if (!b) throw new EvalError(`${name} is not a function`);
        if (args.length < b.arity[0] || args.length > b.arity[1]) throw new EvalError(`${name} takes ${b.arity[0]} to ${b.arity[1]} arguments, not ${args.length}`);
        return b.fn(...args);
      }
      default: throw new EvalError(`the evaluator has no meaning for a ${n.rule}`);
    }
  };
  if (root.rule !== "program") throw new EvalError(`the evaluator starts from a program, not a ${root.rule}`);
  const stmts = kid(root, "stmts");
  if (!stmts) throw new EvalError("there is no statement");
  let last = null;
  for (const s of stmts.kids) {
    const k = s.kids[0];
    if (k.rule === "let") { vars.set(text(k.kids[0]), ev(kid(k, "expr"), new Map(), 0)); last = null; }
    else if (k.rule === "fn") { fns.set(text(k.kids[0]), { params: (kid(k, "params")?.kids ?? []).map(text), body: kid(k, "expr") }); last = null; }
    else last = ev(k, new Map(), 0);
  }
  if (last === null) throw new EvalError("the last statement is not an expression");
  if (!Number.isFinite(last)) throw new EvalError("the result is not a finite number");
  return last;
}

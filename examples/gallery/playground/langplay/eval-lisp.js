// Evaluates the tree of the s-expression grammar as a small Scheme. It reads nodes by rule name:
// Program, Form, List, Quote, Number, String, Symbol. Values: numbers, strings ({ str }), booleans,
// lists (arrays; () is the empty list), symbols ({ sym }), closures and builtins.
import { Fail, fail, guarded, kidsOf, needKid, line, oneLine } from "./evalkit.js";

const MAX_STEPS = 200000;
const MAX_DEPTH = 200;

const isSym = (v) => v !== null && typeof v === "object" && "sym" in v;
const isStr = (v) => v !== null && typeof v === "object" && "str" in v;
const isClosure = (v) => v !== null && typeof v === "object" && "body" in v;

export function show(v) {
  if (typeof v === "number") return String(v);
  if (typeof v === "boolean") return v ? "#t" : "#f";
  if (Array.isArray(v)) return v.length > 60 ? `(${v.slice(0, 60).map(show).join(" ")} …)` : `(${v.map(show).join(" ")})`;
  if (isSym(v)) return v.sym;
  if (isStr(v)) return JSON.stringify(v.str);
  if (isClosure(v)) return "#<lambda>";
  return `#<builtin ${v.name}>`;
}

function unescapeStr(raw) {
  return raw.replace(/\\(.)/gs, (_, c) => (c === "n" ? "\n" : c === "t" ? "\t" : c));
}

// A Form node becomes data. Iterative reading would not be simpler: the parser's own depth bounds this.
function read(form, text) {
  const k = needKid(form, "List", "Quote", "Number", "String", "Symbol");
  const src = text.slice(k.s, k.e);
  switch (k.r) {
    case "List": return kidsOf(k, "Form").map((f) => read(f, text));
    case "Quote": return [{ sym: "quote" }, read(needKid(k, "Form"), text)];
    case "Number": return Number(src);
    case "String": return { str: unescapeStr(src.slice(1, -1)) };
    default: return src === "#t" ? true : src === "#f" ? false : { sym: src };
  }
}

const num = (v, who) => (typeof v === "number" ? v : fail(`${who} needs numbers, but got ${show(v)}`));

function globals() {
  const g = new Map();
  const add = (name, f) => g.set(name, Object.defineProperty(f, "name", { value: name }));
  add("+", (...a) => a.reduce((x, y) => x + num(y, "+"), 0));
  add("*", (...a) => a.reduce((x, y) => x * num(y, "*"), 1));
  add("-", (...a) => (a.length === 1 ? -num(a[0], "-") : a.slice(1).reduce((x, y) => x - num(y, "-"), num(a[0], "-"))));
  add("/", (...a) => a.slice(1).reduce((x, y) => (num(y, "/") === 0 ? fail("division by zero") : x / y), num(a[0], "/")));
  add("mod", (a, b) => (num(b, "mod") === 0 ? fail("division by zero") : ((num(a, "mod") % b) + b) % b));
  for (const [n, f] of [["<", (a, b) => a < b], [">", (a, b) => a > b], ["<=", (a, b) => a <= b], [">=", (a, b) => a >= b], ["=", (a, b) => a === b]]) {
    add(n, (a, b) => f(num(a, n), num(b, n)));
  }
  add("not", (a) => a === false);
  add("list", (...a) => a);
  add("cons", (a, b) => (Array.isArray(b) ? [a, ...b] : fail("cons needs a list as its second argument")));
  add("car", (a) => (Array.isArray(a) && a.length ? a[0] : fail(`car needs a non-empty list, but got ${show(a)}`)));
  add("cdr", (a) => (Array.isArray(a) && a.length ? a.slice(1) : fail(`cdr needs a non-empty list, but got ${show(a)}`)));
  add("null?", (a) => Array.isArray(a) && a.length === 0);
  add("length", (a) => (Array.isArray(a) ? a.length : fail(`length needs a list, but got ${show(a)}`)));
  add("sqrt", (a) => Math.sqrt(num(a, "sqrt")));
  add("abs", (a) => Math.abs(num(a, "abs")));
  add("string-append", (...a) => ({ str: a.map((x) => (isStr(x) ? x.str : fail(`string-append needs strings, but got ${show(x)}`))).join("") }));
  return g;
}

export function evaluateLisp(root, text) {
  return guarded((lines) => {
    if (root.r !== "Program") fail(`the evaluator reads trees whose start rule is named Program; this grammar starts at '${root.r}'`);
    let steps = 0;
    const top = { vars: globals(), up: null };
    const lookup = (env, name) => {
      for (let e = env; e; e = e.up) if (e.vars.has(name)) return e.vars.get(name);
      return fail(`unbound name '${name}'`);
    };
    function ev(x, env, depth) {
      if (++steps > MAX_STEPS) fail(`stopped after ${MAX_STEPS.toLocaleString("en-US")} steps: the program may never end`);
      if (depth > MAX_DEPTH) fail(`calls nest more than ${MAX_DEPTH} deep (this Scheme has no tail calls, so a long loop must be shorter)`);
      if (typeof x === "number" || typeof x === "boolean" || isStr(x)) return x;
      if (isSym(x)) return lookup(env, x.sym);
      if (x.length === 0) return x;
      const head = x[0];
      if (isSym(head)) {
        switch (head.sym) {
          case "quote": return x.length === 2 ? x[1] : fail("quote takes one form");
          case "if": return ev(x[1], env, depth + 1) !== false ? ev(x[2], env, depth + 1) : x.length > 3 ? ev(x[3], env, depth + 1) : [];
          case "begin": return x.slice(1).reduce((_, f) => ev(f, env, depth + 1), []);
          case "and": return x.slice(1).reduce((acc, f) => (acc === false ? false : ev(f, env, depth + 1)), true);
          case "or": return x.slice(1).reduce((acc, f) => (acc !== false ? acc : ev(f, env, depth + 1)), false);
          case "lambda": return makeClosure(x[1], x.slice(2), env, "lambda");
          case "define": {
            if (Array.isArray(x[1]) && isSym(x[1][0])) { env.vars.set(x[1][0].sym, makeClosure(x[1].slice(1), x.slice(2), env, x[1][0].sym)); return { sym: x[1][0].sym, defined: true }; }
            if (!isSym(x[1]) || x.length !== 3) fail("define takes a name and a value, or (name parameters) and a body");
            env.vars.set(x[1].sym, ev(x[2], env, depth + 1));
            return { sym: x[1].sym, defined: true };
          }
          case "let": {
            if (!Array.isArray(x[1])) fail("let takes a list of (name value) pairs");
            const inner = { vars: new Map(), up: env };
            for (const b of x[1]) {
              if (!Array.isArray(b) || b.length !== 2 || !isSym(b[0])) fail("each let binding is (name value)");
              inner.vars.set(b[0].sym, ev(b[1], env, depth + 1));
            }
            return x.slice(2).reduce((_, f) => ev(f, inner, depth + 1), []);
          }
          default: break;
        }
      }
      const f = ev(head, env, depth + 1);
      const args = x.slice(1).map((a) => ev(a, env, depth + 1));
      if (isClosure(f)) {
        if (args.length !== f.params.length) fail(`${f.name} takes ${f.params.length} argument${f.params.length === 1 ? "" : "s"}, but was given ${args.length}`);
        const inner = { vars: new Map(f.params.map((p, i) => [p, args[i]])), up: f.env };
        return f.body.reduce((_, b) => ev(b, inner, depth + 1), []);
      }
      if (typeof f === "function") return f(...args);
      return fail(`${show(f)} is not a function`);
    }
    function makeClosure(params, body, env, name) {
      if (!Array.isArray(params) || !params.every(isSym)) fail("the parameters must be a list of names");
      if (body.length === 0) fail("a function needs a body");
      return { params: params.map((p) => p.sym), body, env, name };
    }
    const forms = kidsOf(root, "Form");
    if (forms.length === 0) fail("the program has no forms");
    let last = [];
    forms.forEach((form, i) => {
      lines.push(line("dim", `> ${oneLine(text.slice(form.s, form.e), 70)}`));
      try {
        last = ev(read(form, text), top, 0);
      } catch (err) {
        if (err instanceof RangeError) fail(`form ${i + 1}: nested too deeply to evaluate`);
        if (err instanceof Fail) err.message = `form ${i + 1}: ${err.message}`;
        throw err;
      }
      lines.push(line("value", last !== null && typeof last === "object" && last.defined ? `defined ${last.sym}` : `=> ${show(last)}`));
    });
    return show(last);
  });
}

// Compiles a calculator tree to code for a stack machine: operands are pushed, an operator pops its
// operands and pushes the result. One instruction per line; a function's body is indented.
import { fail, kidOf, kidsOf, needKid } from "./evalkit.js";

const OPS = { "+": "ADD", "-": "SUB", "*": "MUL", "/": "DIV" };
const MAX_LINES = 300;

export function compileCalc(root, text) {
  const out = [];
  const src = (n) => text.slice(n.s, n.e);
  const emit = (indent, s) => {
    if (out.length === MAX_LINES) out.push("…");
    else if (out.length < MAX_LINES) out.push(indent + s);
  };
  const negated = (n) => src(n).trimStart().startsWith("-");
  function expr(n, ind) {
    switch (n.r) {
      case "Expr": expr(needKid(n, "Sum"), ind); break;
      case "Sum": case "Term": {
        const parts = kidsOf(n, n.r === "Sum" ? "Term" : "Unary", n.r === "Sum" ? "AddOp" : "MulOp");
        expr(parts[0], ind);
        for (let i = 1; i + 1 < parts.length; i += 2) { expr(parts[i + 1], ind); emit(ind, OPS[src(parts[i])]); }
        break;
      }
      case "Unary": if (negated(n)) { expr(needKid(n, "Unary"), ind); emit(ind, "NEG"); } else expr(needKid(n, "Power"), ind); break;
      case "Exponent": if (negated(n)) { expr(needKid(n, "Exponent"), ind); emit(ind, "NEG"); } else expr(needKid(n, "Power"), ind); break;
      case "Power": {
        expr(needKid(n, "Atom"), ind);
        const ex = kidOf(n, "Exponent");
        if (ex) { expr(ex, ind); emit(ind, "POW"); }
        break;
      }
      case "Atom": expr(needKid(n, "Number", "Call", "Name", "Parens"), ind); break;
      case "Parens": expr(needKid(n, "Expr"), ind); break;
      case "Number": emit(ind, `PUSH ${src(n)}`); break;
      case "Name": emit(ind, `LOAD ${src(n)}`); break;
      case "Call": {
        const args = kidOf(n, "Args");
        const list = args ? kidsOf(args, "Expr") : [];
        for (const a of list) expr(a, ind);
        emit(ind, `CALL ${src(needKid(n, "Name"))}/${list.length}`);
        break;
      }
      default: fail(`the compiler does not know a '${n.r}' node`);
    }
  }
  if (root.r !== "Program") fail(`the compiler reads trees whose start rule is named Program; this grammar starts at '${root.r}'`);
  for (const st of kidsOf(root, "Stmt")) {
    const inner = needKid(st, "Let", "Fn", "Expr");
    if (inner.r === "Let") { expr(needKid(inner, "Expr"), ""); emit("", `STORE ${src(needKid(inner, "Name"))}`); }
    else if (inner.r === "Fn") {
      const params = kidsOf(needKid(inner, "Params"), "Name").map(src);
      emit("", `FUNC ${src(needKid(inner, "Name"))}(${params.join(", ")})`);
      expr(needKid(inner, "Expr"), "  ");
      emit("  ", "RET");
    } else { expr(inner, ""); emit("", "PRINT"); }
  }
  return out;
}

// @ts-nocheck: these tests probe a dynamic tree and print it; the code under test is checked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { stmts, codes, sx, tx, px, file } from "./helpers.js";

const one = (body) => stmts(body)[0];

test("[var.let-var] let and var, with and without a type or a value", () => {
  const [a, b, c, d] = stmts("let a = 1\nvar b: [int] = []\nlet c: int\nvar d: f64? = none");
  assert.deepEqual([a.type, a.mutable, a.pattern.name], ["Let", false, "a"]);
  assert.deepEqual([b.mutable, tx(b.declType), sx(b.value)], [true, "[int]", "[]"]);
  assert.deepEqual([c.declType && tx(c.declType), c.value], ["int", null]);
  assert.equal(tx(d.declType), "f64?");
});

test("[rec.tuple] a tuple pattern in let, with _ to skip", () => {
  const s = one("let (a, _) = t");
  assert.equal(s.pattern.type, "TuplePattern");
  assert.deepEqual(s.pattern.items.map((i) => i.name), ["a", "_"]);
});

test("[fn.lambda] a local let holding a typed lambda", () => {
  assert.equal(sx(one("let f = (a: int) -> int => a * 2").value), "(fn (a) (* a 2))");
});

test("[num.operators] assignment and compound assignment targets", () => {
  for (const op of ["=", "+=", "-=", "*=", "/=", "%="]) {
    const s = one(`x ${op} 1`);
    assert.deepEqual([s.type, s.op, sx(s.target)], ["Assign", op, "x"], op);
  }
});

test("[rec.change] assignment to fields, elements and map entries", () => {
  assert.equal(sx(one("r.a = 1").target), "(. r a)");
  assert.equal(sx(one("xs[i].f += 1").target), "(. (idx xs i) f)");
  assert.equal(sx(one("m[k, default: 0] += 1").target), "(idx m k default:0)");
  assert.equal(sx(one("r.m[k] = v").target), "(idx (. r m) k)");
});

test("[lines.statements] a newline ends a statement; no semicolons", () => {
  assert.equal(stmts("let a = 1\nlet b = 2\nf(a)").length, 3);
  assert.deepEqual(codes("fn f() {\nlet a = 1;\n}"), ["E013"]);
  assert.deepEqual(codes("fn f() {\nlet a = 1 let b = 2\n}"), ["E001"]);
});

test("[settle.lex-brackets] a block ends at } and a one-line block needs no newline", () => {
  assert.equal(stmts("if a { b() }").length, 1);
  assert.equal(stmts("if a { b()\n c() }")[0].then.stmts.length, 2);
});

test("[settle.lex-brackets] newlines still end statements in a block nested in parentheses", () => {
  const s = one("xs.each((x) => {\n  a(x)\n  b(x)\n})");
  const lam = s.expr.args[0].value;
  assert.equal(lam.body.type, "Block");
  assert.equal(lam.body.stmts.length, 2);
});

test("[loop.forms] for over a list, an unused name, indexed, a map, a range", () => {
  const forms = {
    "for x in xs { f(x) }": ["x", "xs"],
    "for _ in 0 ..< n { f() }": ["_", "(.. 0 n)"],
    "for i in 0 ..< n + 1 { f() }": ["i", "(.. 0 (+ n 1))"],
    "for i in a ..< b.count - 1 { f() }": ["i", "(.. a (- (. b count) 1))"],
    "for (i, x) in xs.indexed() { f() }": ["(i,x)", "(call (. xs indexed))"],
    "for (k, v) in m { f() }": ["(k,v)", "m"],
    "for (a, _) in pairs { f() }": ["(a,_)", "pairs"],
  };
  for (const [src, [binding, iter]] of Object.entries(forms)) {
    const s = one(src);
    const b = s.binding.type === "TuplePattern" ? `(${s.binding.items.map((i) => i.name).join(",")})` : s.binding.name;
    assert.deepEqual([s.type, b, sx(s.iter)], ["For", binding, iter], src);
  }
});

test("[loop.range] a range bound may be any int expression, and ..< binds looser than arithmetic", () => {
  assert.equal(sx(one("for i in f(a) ..< g(b) * 2 { }").iter), "(.. (call f a) (* (call g b) 2))");
});

test("[loop.no-bare-range] for with .. is refused", () => {
  assert.deepEqual(codes("fn f() {\nfor i in 0 .. n { }\n}"), ["E014"]);
});

test("[loop.forms] while, break, continue", () => {
  const s = one("while a < 3 {\n  if b { break }\n  continue\n}");
  assert.equal(s.type, "While");
  assert.deepEqual(s.body.stmts.map((x) => x.type), ["If", "Continue"]);
  assert.equal(s.body.stmts[0].then.stmts[0].type, "Break");
});

test("[fn.if] if, else if, else", () => {
  const s = one("if a { x() } else if b { y() } else { z() }");
  assert.equal(s.type, "If");
  assert.equal(s.else.type, "If");
  assert.equal(s.else.else.type, "Block");
  assert.equal(one("if a { x() }").else, null);
});

test("[settle.lex-continuation] return with its value on the next line returns nothing", () => {
  const ss = stmts("return\nfoo()");
  assert.equal(ss[0].value, null);
  assert.equal(ss.length, 2);
  assert.equal(sx(one("return a + 1").value), "(+ a 1)");
  assert.equal(one("if a { return }").then.stmts[0].value, null);
});

test("[rec.match-expression] return match", () => {
  assert.equal(one("return match u {\n  .a => 1\n  _ => 2\n}").value.type, "MatchExpr");
});

test("[settle.lex-arms] match arms are separated by newlines; a block arm may return", () => {
  const m = one("match u {\n  .a(x) => {\n    return x\n  }\n  .b => y()\n  _ => { z() }\n}");
  assert.equal(m.type, "Match");
  assert.deepEqual(m.arms.map((a) => a.body.type), ["Block", "Call", "Block"]);
});

test("[settle.lex-arms] a comma separates only the patterns of one arm", () => {
  const m = one("match u {\n  .a, .b => 1()\n  _ => 2()\n}");
  assert.deepEqual(m.arms.map((a) => a.patterns.length), [2, 1]);
  assert.deepEqual(codes("fn f() {\nmatch u {\n  .a => 1(), .b => 2()\n}\n}"), ["E001"]);
});

test("[settle.lex-arms] a line starting with . is a new arm when its pattern is followed by => or a comma; else it continues a chain", () => {
  const m = one("match u {\n  .a => f(x)\n    .g()\n  .b(v) => v\n  _ => 0\n}");
  assert.equal(m.arms.length, 3);
  assert.equal(sx(m.arms[0].body), "(call (. (call f x) g))");
  const m2 = one("match u {\n  .a => f()\n  .b, .c => 1\n  _ => 0\n}");
  assert.deepEqual(m2.arms.map((a) => a.patterns.length), [1, 2, 1]);
});

test("[settle.patterns] every pattern form", () => {
  const pats = ["Color.red", ".a(x, y)", ".a(y: z)", ".a(_)", ".ok(v)", ".failed(e)", ".ok", "1", "'c'", '"s"', "-1", "_"];
  for (const p of pats) {
    const m = one(`match u {\n  ${p} => 1()\n}`);
    assert.equal(px(m.arms[0].patterns[0]), p === ".a(y: z)" ? ".a(y:z)" : p === ".a(x, y)" ? ".a(x y)" : p, p);
  }
});

test("[rec.pattern-binding] binders by name, in any order, some left out, or renamed", () => {
  const p = one("match u {\n  .c(f2, f1: g) => 1()\n}").arms[0].patterns[0];
  assert.deepEqual(p.binders.map((b) => [b.field, b.local]), [["f2", "f2"], ["f1", "g"]]);
  assert.equal(one("match u {\n  .c => 1()\n}").arms[0].patterns[0].binders, null);
});

test("[settle.patterns] patterns do not nest; no guards, tuples or ranges", () => {
  for (const p of [".a(.b)", ".a(x) if x > 1", "(a, b)", "1 ... 3", "1 ..< 3", "none", "x"]) {
    assert.ok(codes(`fn f() {\nmatch u {\n  ${p} => 1()\n}\n}`).length > 0, p);
  }
  assert.ok(codes("fn f() {\nmatch u {\n  .a(.b) => 1()\n}\n}").includes("E015"));
});

test("[absent.no-if-let] if let and guard let are refused, naming the test to write", () => {
  const r = file("fn f() {\nif let x = y { }\n}");
  assert.equal(r.diagnostics[0].code, "E007");
  assert.match(r.diagnostics[0].tip, /!= none/);
  assert.equal(file("fn f() {\nguard let x = y else { return }\n}").diagnostics[0].code, "E007");
});

test("[fail.no-throw] throw, catch and do are refused, naming fail", () => {
  const r = file('fn f() {\nthrow "x"\n}');
  assert.equal(r.diagnostics[0].code, "E007");
  assert.match(r.diagnostics[0].tip, /fail\(/);
  assert.equal(file("fn f() {\ndo { }\n}").diagnostics[0].code, "E007");
  assert.equal(file("fn f() {\ntry x() catch e { }\n}").diagnostics[0].code, "E007");
});

test("[fail.match] match on a failing call", () => {
  const m = one("match f(x) {\n  .ok(v) => g(v)\n  .failed(e) => h(e)\n}");
  assert.equal(sx(m.subject), "(call f x)");
});

test("[decide.discard] a call may stand as a statement", () => {
  assert.equal(one("f(a)").type, "ExprStmt");
  assert.equal(one("try f(a)").expr.type, "Try");
  assert.equal(one("fail(\"x\")").expr.type, "Fail");
});

test("[settle.lex-continuation] a statement starting with a binary operator is refused", () => {
  assert.ok(codes("fn f() {\nlet a = b\n  && c\n}").includes("E008"));
});

test("[list.change] a call on a var, and a chain of changing calls", () => {
  assert.equal(sx(one("xs.push(1)").expr), "(call (. xs push) 1)");
  assert.equal(sx(one("r.xs.push(x)").expr), "(call (. (. r xs) push) x)");
  assert.equal(sx(one("m[k, default: []].push(x)").expr), "(call (. (idx m k default:[]) push) x)");
});

test("recovery: an error in one statement does not hide the next", () => {
  const r = file("fn f() {\nlet a = (\nlet b = 2 +\n}\nfn g() { let ok = 1 }\nfn h() {\nlet z = 1 1\n}");
  assert.ok(r.diagnostics.length >= 2);
  assert.equal(r.tree.decls.some((d) => d.name === "g"), true);
});

test("never throws on garbage", () => {
  const junk = ["", "bench", "bench 1 fn", "}{", "fn", "fn f(", "fn f() {", "record", "record R {", 'use', 'use "x" {', "match", "let", "((((", "\"{", "enum E {a,", "union U { a(", "type T =", "[", "fn f() { match x { .a => } }", "fn f() { for in }", "\0\0"];
  for (const s of junk) {
    for (const src of [s, "bench 1\n" + s]) {
      const r = file(s);
      assert.equal(typeof r.ok, "boolean");
      assert.ok(Array.isArray(r.diagnostics));
      if (!r.ok) assert.ok(r.diagnostics.length > 0);
      assert.doesNotThrow(() => JSON.stringify(r), src);
    }
  }
});

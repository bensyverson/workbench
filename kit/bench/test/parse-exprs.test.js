// @ts-nocheck: these tests probe a dynamic tree and print it; the code under test is checked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { expr, sx, exprCodes, tx } from "./helpers.js";

const eq = (src, want) => assert.equal(sx(expr(src)), want, src);

test("[decide.precedence] each level binds tighter than the next", () => {
  eq("a || b && c", "(|| a (&& b c))");
  eq("a && b == c", "(&& a (== b c))");
  eq("a == b + c", "(== a (+ b c))");
  eq("a + b * c", "(+ a (* b c))");
  eq("a * b ** c", "(* a (** b c))");
  eq("a + b << c", "(+ a (<< b c))");
  eq("a << b * c", "(* (<< a b) c)");
});

test("[decide.precedence] levels 4 to 6: shift above multiply above add", () => {
  eq("a * b << c", "(* a (<< b c))");
  eq("a + b & c", "(+ a (& b c))");
  eq("a | b & c", "(| a (& b c))");
  eq("a ^ b | c", "(| (^ a b) c)");
  eq("a *% b +% c", "(+% (*% a b) c)");
  eq("a -| b +| c", "(+| (-| a b) c)");
});

test("[decide.precedence] arithmetic is left-associative, ** and ?? are right-associative", () => {
  eq("a - b - c", "(- (- a b) c)");
  eq("a / b % c", "(% (/ a b) c)");
  eq("a ** b ** c", "(** a (** b c))");
  eq("a ?? b ?? c", "(?? a (?? b c))");
  eq("a && b && c", "(&& (&& a b) c)");
});

test("[decide.precedence] prefix operators bind tighter than ** and binary operators", () => {
  eq("-a * b", "(* (- a) b)");
  eq("!a && b", "(&& (! a) b)");
  eq("~a & b", "(& (~ a) b)");
  eq("2 ** -1", "(** 2 -1)");
  eq("a ** -b", "(** a (- b))");
});

test("[decide.precedence] postfix binds tightest", () => {
  eq("-a.b", "(- (. a b))");
  eq("a.b(c)[d]?.e", "(?. (idx (call (. a b) c) d) e)");
  eq("!xs.isEmpty", "(! (. xs isEmpty))");
});

test("[decide.precedence] comparisons and is are not associative", () => {
  assert.deepEqual(exprCodes("a < b < c"), ["E009"]);
  assert.deepEqual(exprCodes("a == b != c"), ["E009"]);
  assert.deepEqual(exprCodes("a < b == c"), ["E009"]);
  assert.deepEqual(exprCodes("(a < b) == c"), []);
});

test("[decide.precedence] ?? sits below arithmetic and above comparison", () => {
  eq("(a ?? b) + c", "(+ (paren (?? a b)) c)");
  eq("a ?? b == c", "(== (?? a b) c)");
  eq("a ?? (b + 1)", "(?? a (paren (+ b 1)))");
  eq("a ?? b.c", "(?? a (. b c))");
});

test("[absent.chain-fallback] ?? with unparenthesized arithmetic is refused", () => {
  assert.deepEqual(exprCodes("a ?? b + 1"), ["E010"]);
  assert.deepEqual(exprCodes("a + 1 ?? b"), ["E010"]);
  assert.deepEqual(exprCodes("a * 2 ?? 0"), ["E010"]);
  assert.deepEqual(exprCodes("(a + 1) ?? b"), []);
});

test("[decide.precedence] unary minus on a ** base is refused, with a tip", () => {
  assert.deepEqual(exprCodes("-2 ** 2"), ["E011"]);
  assert.deepEqual(exprCodes("-x ** 2"), ["E011"]);
  assert.deepEqual(exprCodes("-(2 ** 2)"), []);
  assert.deepEqual(exprCodes("(-2) ** 2"), []);
  assert.deepEqual(exprCodes("2 ** -1"), []);
});

test("[decide.precedence] try covers the postfix expression to its right", () => {
  eq("try f(x) + 1", "(+ (try (call f x)) 1)");
  eq("try f(x).g", "(try (. (call f x) g))");
  eq("-try f(x)", "(- (try (call f x)))");
});

test("[fail.try] try may mark a call anywhere an expression goes", () => {
  eq("f(try g(x), try h(y))", "(call f (try (call g x)) (try (call h y)))");
  eq("xs.map((x) => try f(x))", "(call (. xs map) (fn (x) (try (call f x))))");
  eq("k(try f())", "(call k (try (call f)))");
});

test("[settle.lex-numbers] a leading - folds into the literal", () => {
  const n = expr("-2147483648");
  assert.equal(n.type, "Int");
  assert.equal(n.value, -2147483648);
  assert.equal(n.raw, "-2147483648");
  assert.equal(expr("-0.5").type, "Float");
  eq("-2.abs()", "(- (call (. 2 abs)))");
  eq("a - 1", "(- a 1)");
  eq("a -1", "(- a 1)");
});

test("[num.literal-syntax] literals", () => {
  assert.equal(expr("0xd800").value, 0xd800);
  assert.equal(expr("1e-6").type, "Float");
  assert.equal(expr("3").type, "Int");
  assert.equal(expr("3.0").type, "Float");
});

test("[settle.lex-numbers] tuple indexes chain", () => {
  eq("t.0.1", "(. (. t 0) 1)");
  eq("t?.0", "(?. t 0)");
});

test("[types.table] other literals", () => {
  eq("true", "true");
  eq("none", "none");
  eq("'a'", "'a'");
  assert.equal(expr("false").value, false);
  assert.equal(expr("'\\n'").value, "\n");
});

test("[str.interpolation] interpolated expressions are parsed, with their spans", () => {
  const s = expr('"a {x + 1} b"');
  assert.equal(sx(s), '"a {(+ x 1)} b"');
  const p = s.parts[1];
  assert.equal(p.type, "Interp");
  assert.equal(p.expr.range[1] - p.expr.range[0], 5);
});

test("[str.fixed][str.commas] interpolation formats", () => {
  assert.equal(sx(expr('"{x:.2}"')), '"{x:.2}"');
  assert.equal(sx(expr('"{n:,}{x:,.1}"')), '"{n:,}{x:,.1}"');
});

test("[str.any-expr] any expression, including a string literal", () => {
  assert.equal(sx(expr('"{xs.join(", ")}"')), '"{(call (. xs join) \\", \\")}"');
  assert.equal(sx(expr('"{if a { "x" } else { "y" }}"')), '"{(if a \\"x\\" \\"y\\")}"');
});

test("[str.interpolation] an error inside the braces points inside the string", () => {
  assert.deepEqual(exprCodes('"{a +}"'), ["E001"]);
});

test("[call.ufcs] calls and chains", () => {
  eq("a.f(b, c)", "(call (. a f) b c)");
  eq("f()", "(call f)");
  eq("core.min(a, b)", "(call (. core min) a b)");
  eq("pkg.f(1)", "(call (. pkg f) 1)");
});

test("[lines.statements] a line starting with . or ?. continues a chain", () => {
  eq("a\n    .f()\n    ?.g\n    .h(1)", "(call (. (?. (call (. a f)) g) h) 1)");
});

test("[settle.lex-brackets] newlines are free inside ( ) and [ ]", () => {
  eq("f(\n  a,\n  b\n)", "(call f a b)");
  eq("[\n  1,\n  2\n]", "[1 2]");
  eq("(a\n + b)", "(paren (+ a b))");
});

test("[lines.statements] a line ending in an operator or comma continues", () => {
  eq("a +\n  b", "(+ a b)");
  eq("a &&\n  b ||\n  c", "(|| (&& a b) c)");
  eq("f(a,\n  b)", "(call f a b)");
});

test("[settle.lex-continuation] an operator starting the next line is refused, with a tip", () => {
  assert.deepEqual(exprCodes("a\n  && b"), ["E008"]);
  assert.deepEqual(exprCodes("a\n  + b"), ["E008"]);
});

test("[lines.trailing-commas] trailing commas in calls and lists", () => {
  eq("f(a, b,)", "(call f a b)");
  eq("[1, 2,]", "[1 2]");
  eq("[a: 1, b: 2,]", "[a:1 b:2]");
});

test("[lines.keyword-fields] a keyword after a dot is a field name", () => {
  eq("r.type", "(. r type)");
  eq("r.match.in", "(. (. r match) in)");
  eq("r?.fn", "(?. r fn)");
});

test("[list.type][map.type] list and map literals", () => {
  eq("[]", "[]");
  eq("[1, 2, 3]", "[1 2 3]");
  eq('["a": 1, "b": 2]', '["a":1 "b":2]');
  eq("[(1, 2), (3, 4)]", "[(tuple 1 2) (tuple 3 4)]");
});

test("[settle.parse-forms] empty collection constructors", () => {
  eq("[int]()", "(new [int])");
  eq("[String: [int]]()", "(new [String: [int]])");
  eq("Set<String>()", "(new Set<String>)");
  eq("Set<Set<int>>()", "(new Set<Set<int>>)");
  eq("[f64 max 4]()", "(new [f64 max 4])");
  eq("[(int, int)]()", "(new [(int, int)])");
  eq("Set([1, 2])", "(call Set [1 2])");
  eq("List(3, (i) => i)", "(call List 3 (fn (i) i))");
});

test("[settle.parse-forms] a ( is a lambda when the matching ) is followed by => or ->", () => {
  eq("(a, b) => a + b", "(fn (a b) (+ a b))");
  eq("() => 1", "(fn () 1)");
  eq("(a) => { return a }", "(fn (a) {block})");
  eq("(a: int) -> int => a", "(fn (a) a)");
  eq("(a, b)", "(tuple a b)");
  eq("(a)", "(paren a)");
  eq("((a))", "(paren (paren a))");
});

test("[fn.lambda] typed lambda parameters and return type", () => {
  const l = expr("(a: int, b: f64?) -> f64 => 1.0");
  assert.deepEqual(l.params.map((p) => [p.name, tx(p.paramType)]), [["a", "int"], ["b", "f64?"]]);
  assert.equal(tx(l.ret), "f64");
  assert.equal(expr("(a) => a").params[0].paramType, null);
  assert.equal(expr("(a) => a").ret, null);
});

test("[settle.parse-forms] a lambda's body extends as far right as it can", () => {
  eq("(a) => a + 1 == 2 && b", "(fn (a) (&& (== (+ a 1) 2) b))");
  eq("f((a) => a + 1, 2)", "(call f (fn (a) (+ a 1)) 2)");
});

test("[settle.parse-forms] a lambda parameter may be _", () => {
  eq("(_, x) => x", "(fn (_ x) x)");
});

test("[inout.syntax] & marks an inout argument at its start", () => {
  eq("f(&v, q)", "(call f &v q)");
  eq("f(&a.x, &a.y)", "(call f &(. a x) &(. a y))");
  eq("f(&xs[i])", "(call f &(idx xs i))");
  eq("f(&m[k, default: 0])", "(call f &(idx m k default:0))");
  eq("a & b", "(& a b)");
  eq("f(a & b)", "(call f (& a b))");
});

test("[call.args] labels on arguments, including the keyword else", () => {
  eq("Glass(name: a, nd: 1.5)", "(call Glass name:a nd:1.5)");
  eq("unwrap(a, (x) => x, else: 0)", "(call unwrap a (fn (x) x) else:0)");
});

test("[map.default] an index with default:", () => {
  eq("m[k]", "(idx m k)");
  eq("m[k, default: 0]", "(idx m k default:0)");
  eq("m[k, default: []].count", "(. (idx m k default:[]) count)");
});

test("[rec.record] construction, the .() shorthand and with", () => {
  eq("R(a: 1, b: 2)", "(call R a:1 b:2)");
  eq("r.with(a: 1, b: 2)", "(call (. r with) a:1 b:2)");
  eq(".(a: 1, b: 2)", "(.(a:1 b:2))");
});

test("[rec.enum][rec.union] enum members and union cases, qualified or by leading dot", () => {
  eq(".red", ".red");
  eq("Color.red", "(. Color red)");
  eq(".missed(pts: pts)", "(.missed pts:pts)");
  eq(".through(ray: a, pts: b)", "(.through ray:a pts:b)");
  eq("Trace.missed(pts: pts)", "(call (. Trace missed) pts:pts)");
});

test("[rec.match-ends-function] u is .case tests the case alone", () => {
  eq("u is .a", "(is u .a)");
  eq("u is .a && b", "(&& (is u .a) b)");
  eq("u is Color.red", "(is u Color.red)");
});

test("[fail.fail] fail(...) is an expression", () => {
  eq("a ?? fail(\"m\")", '(?? a (fail "m"))');
  eq("if c { 1 } else { fail(\"m\") }", '(if c 1 (fail "m"))');
});

test("[fn.if][settle.branch-values] if as an expression, with else if", () => {
  eq("if a { 1 } else { 2 }", "(if a 1 2)");
  eq("if a { 1 } else if b { 2 } else { 3 }", "(if a 1 (if b 2 3))");
  eq("if a {\n  1\n} else {\n  2\n}", "(if a 1 2)");
});

test("[settle.branch-values] an if expression needs its else, and one expression per branch", () => {
  assert.deepEqual(exprCodes("if a { 1 }"), ["E001"]);
  assert.deepEqual(exprCodes("if a { 1 2 } else { 3 }"), ["E001"]);
});

test("[settle.lex-continuation] else must follow } on the same line", () => {
  assert.deepEqual(exprCodes("if a { 1 }\n else { 2 }"), ["E018"]);
});

test("[rec.match-expression][rec.pattern-binding] match as an expression", () => {
  eq("match u {\n  .a(x) => x\n  .b => 0\n}", "(match u .a(x)=>x .b=>0)");
  eq("match u {\n  .a, .b => 1\n  _ => 2\n}", "(match u .a,.b=>1 _=>2)");
  eq('match s {\n  "x", "y" => 1\n  _ => 2\n}', '(match s "x","y"=>1 _=>2)');
});

test("[rec.match-expression] match expression arms are expressions, not blocks", () => {
  assert.deepEqual(exprCodes("match u {\n  .a => { 1 }\n}"), ["E001"]);
});

test("[fn.recursion] never nests past a limit, and never throws", () => {
  const deep = "(".repeat(5000) + "1" + ")".repeat(5000);
  assert.deepEqual(exprCodes(deep).length > 0, true);
  const chain = Array(3000).fill("a").join(" + ");
  assert.doesNotThrow(() => exprCodes(chain));
});

test("[decide.precedence] ..< outside a for is refused", () => {
  assert.deepEqual(exprCodes("0 ..< n"), ["E019"]);
});

test("[loop.no-bare-range] there is no .. without <", () => {
  assert.deepEqual(exprCodes("0 .. n"), ["E014"]);
});

test("[stage2] ... (a range in a module) is refused with the stage-2 code", () => {
  assert.deepEqual(exprCodes("a...b"), ["E006"]);
});

test("[settle.keywords] _ is not a value", () => {
  assert.deepEqual(exprCodes("_"), ["E001"]);
});

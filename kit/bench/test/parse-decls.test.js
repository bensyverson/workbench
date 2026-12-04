// @ts-nocheck: these tests probe a dynamic tree and print it; the code under test is checked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseBench } from "../parser.js";
import { file, tree, decl, codes, tx, sx, nodes } from "./helpers.js";

test("[lines.edition] the first line is `bench 1`", () => {
  const r = parseBench("bench 1\n");
  assert.equal(r.ok, true);
  assert.equal(r.tree.type, "File");
  assert.equal(r.tree.edition, 1);
});

test("[lines.edition] a missing or unknown edition is refused, and parsing goes on", () => {
  const r = parseBench("fn f() {}\n");
  assert.equal(r.ok, false);
  assert.equal(r.diagnostics[0].code, "E005");
  assert.equal(r.tree.decls.length, 1);
  assert.equal(parseBench("bench 2\n").diagnostics[0].code, "E005");
  assert.equal(parseBench("// c\nbench 1\n").diagnostics[0].code, "E005");
  assert.equal(parseBench("").diagnostics[0].code, "E005");
});

test("[lines.imports] use with braces, a rename, and a trailing comma", () => {
  const u = tree('use "geo.bench" { a, B as C, }\n').uses[0];
  assert.equal(u.path, "geo.bench");
  assert.equal(u.isFile, true);
  assert.deepEqual(u.names.map((n) => [n.name, n.as ?? null]), [["a", null], ["B", "C"]]);
});

test("[lines.imports][settle.lex-brackets] a use list spans lines, and the closing brace may start one", () => {
  const u = tree('use "pkg" {\n  a,\n  b\n}\n').uses[0];
  assert.equal(u.isFile, false);
  assert.deepEqual(u.names.map((n) => n.name), ["a", "b"]);
});

test("[settle.namespace] use with no braces is allowed for a package and a file", () => {
  const t = tree('use "pkg"\nuse "x.bench"\n');
  assert.deepEqual(t.uses.map((u) => u.names), [null, null]);
  assert.deepEqual(t.uses.map((u) => u.isFile), [false, true]);
});

test("[settle.namespace] uses come first, before any other declaration", () => {
  assert.deepEqual(codes('fn f() {}\nuse "x.bench" { a }\n'), ["E016"]);
});

test("[lines.pub] pub goes first and marks a declaration", () => {
  const t = tree("pub fn f() {}\npub record R { a: int }\npub let K: int = 1\nenum E { a }\npub type T = int\npub enum F { a }\npub union U { a }");
  assert.deepEqual(t.decls.map((d) => d.pub), [true, true, true, false, true, true, true]);
  assert.deepEqual(t.decls.map((d) => d.type), ["FnDecl", "RecordDecl", "ConstDecl", "EnumDecl", "AliasDecl", "EnumDecl", "UnionDecl"]);
});

test("[lines.constants] a top-level constant takes any expression, and var is refused", () => {
  const d = decl("let NAMES: Set<String> = Set([\"a\", \"b\"])");
  assert.equal(d.name, "NAMES");
  assert.equal(tx(d.declType), "Set<String>");
  assert.equal(sx(d.value), '(call Set ["a" "b"])');
  assert.deepEqual(codes("var X: int = 1"), ["E020"]);
});

test("[lines.alias] a type alias", () => {
  const d = decl("type Pts = [(f64, f64)]");
  assert.equal(d.type, "AliasDecl");
  assert.equal(tx(d.aliasOf), "[(f64, f64)]");
});

test("[lines.comments] a doc comment attaches to the declaration that follows", () => {
  const t = tree("/// One.\n/// Two.\npub fn f() {}\n\nfn g() {}\n");
  assert.equal(t.decls[0].doc, "One.\nTwo.");
  assert.equal(t.decls[1].doc, null);
});

test("[lines.decl-order] declarations in any order parse the same", () => {
  assert.equal(tree("fn a() {}\nfn b() {}").decls.length, 2);
});

test("[fn.declaration] parameters, defaults, return type, no return type", () => {
  const d = decl("fn f(a: int, b: f64 = 1.5) -> [int] { return [] }");
  assert.deepEqual(d.params.map((p) => p.name), ["a", "b"]);
  assert.equal(tx(d.ret), "[int]");
  assert.equal(sx(d.params[1].default), "1.5");
  assert.equal(decl("fn g() {}").ret, null);
});

test("[lines.trailing-commas] trailing commas in parameters", () => {
  assert.equal(decl("fn f(a: int, b: int,) {}").params.length, 2);
});

test("[fn.function-param][inout.syntax] a function-typed parameter and an inout parameter", () => {
  const d = decl("fn f(g: (int, f64) -> bool, st: inout State) {}");
  assert.equal(tx(d.params[0].paramType), "(int, f64) -> bool");
  assert.equal(d.params[0].inout, false);
  assert.equal(d.params[1].inout, true);
  assert.equal(tx(d.params[1].paramType), "State");
});

test("[gen.inference][gen.opaque] type parameters after the name", () => {
  const d = decl("fn least<T, K>(xs: [T], less: (T, T) -> bool) -> T? {}");
  assert.deepEqual(d.typeParams, ["T", "K"]);
  assert.equal(tx(d.ret), "T?");
});

test("[fail.syntax] fails and fails <E> after the return type", () => {
  assert.deepEqual(decl("fn f() -> int fails {}").fails, { errorType: null });
  assert.equal(tx(decl("fn f() -> int fails Stopped {}").fails.errorType), "Stopped");
  assert.equal(decl("fn f() -> int {}").fails, null);
  assert.equal(decl("fn f() fails {}").ret, null);
});

test("[rec.record] fields with defaults and optional types", () => {
  const d = decl("record S { radius: f64, t: f64? = none, stop: bool? }");
  assert.deepEqual(d.fields.map((f) => f.name), ["radius", "t", "stop"]);
  assert.equal(tx(d.fields[1].fieldType), "f64?");
  assert.equal(sx(d.fields[1].default), "none");
  assert.equal(d.fields[0].default, null);
});

test("[lines.trailing-commas][settle.lex-brackets] record, enum, union braces take newlines and trailing commas", () => {
  const t = tree("record R {\n  a: int,\n  b: int,\n}\nenum E {\n  x,\n  y\n}\nunion U {\n  p(a: int),\n  q\n}");
  assert.equal(t.decls[0].fields.length, 2);
  assert.deepEqual(t.decls[1].members.map((m) => m.name), ["x", "y"]);
  assert.deepEqual(t.decls[2].cases.map((c) => [c.name, c.fields.length]), [["p", 1], ["q", 0]]);
});

test("[rec.enum] an enum", () => {
  assert.deepEqual(decl("enum Color { red, green, blue }").members.map((m) => m.name), ["red", "green", "blue"]);
});

test("[rec.union] a union with fields, with a recursive case", () => {
  const d = decl("union Expr { not(e: Expr), seq(items: [Expr]), lit(v: int), nop }");
  assert.deepEqual(d.cases.map((c) => c.name), ["not", "seq", "lit", "nop"]);
  assert.equal(tx(d.cases[1].fields[0].fieldType), "[Expr]");
});

test("[values.recursive-types] a record may hold its own type", () => {
  assert.equal(tx(decl("record Node { kids: [Node], up: Node? }").fields[1].fieldType), "Node?");
});

test("[lines.keyword-fields] a keyword may be a field name", () => {
  assert.deepEqual(decl("record R { type: int, match: int }").fields.map((f) => f.name), ["type", "match"]);
  assert.deepEqual(decl("union U { in(is: int) }").cases[0].fields.map((f) => f.name), ["is"]);
});

test("[types.table] every type form", () => {
  const cases = {
    "int": "int", "Set<String>": "Set<String>", "[int]": "[int]", "[String: int]": "[String: int]",
    "(int, f64)": "(int, f64)", "int?": "int?", "(int, f64) -> bool": "(int, f64) -> bool",
    "[[int]]": "[[int]]", "[int?]": "[int?]", "geo.Glass": "geo.Glass", "vec3": "vec3", "Bytes": "Bytes",
    "[(int, [String])]": "[(int, [String])]", "[String: [int]]": "[String: [int]]", "Set<(int, int)>": "Set<(int, int)>",
  };
  for (const [src, want] of Object.entries(cases)) {
    assert.equal(tx(decl(`type T = ${src}`).aliasOf), want, src);
  }
});

test("[settle.lex-misc] a >> closing nested type arguments is two closings", () => {
  assert.equal(tx(decl("type T = Set<Set<int>>").aliasOf), "Set<Set<int>>");
  assert.equal(tx(decl("type T = [String: Set<Set<int>>]").aliasOf), "[String: Set<Set<int>>]");
});

test("[list.type][decide.capacity] a list with a max", () => {
  assert.equal(tx(decl("type T = [int max 8]").aliasOf), "[int max 8]");
  assert.equal(tx(decl("type T = [f64 max LIMIT]").aliasOf), "[f64 max LIMIT]");
});

test("[decide.function-type-unit] a function type returning nothing is -> ()", () => {
  assert.equal(tx(decl("type T = (int) -> ()").aliasOf), "(int) -> ()");
  assert.equal(tx(decl("type T = () -> int").aliasOf), "() -> int");
});

test("[fail.function-types] a function type may fail", () => {
  assert.equal(tx(decl("type T = (int) -> int fails").aliasOf), "(int) -> int fails");
  assert.equal(tx(decl("type T = (int) -> int fails Oops").aliasOf), "(int) -> int fails Oops");
  const d = decl("fn f(g: (int) -> int fails, h: int) {}");
  assert.equal(tx(d.params[0].paramType), "(int) -> int fails");
  assert.equal(d.params.length, 2);
});

test("[decide.no-nested-optional] T?? parses as nested optionals (the checker refuses it)", () => {
  assert.equal(tx(decl("type T = int??").aliasOf), "int??");
});

test("[settle.lex-continuation] a line ending in ? as a type suffix does not continue", () => {
  const s = tree("fn f() {\n  let x: int?\n  x = none\n}").decls[0].body.stmts;
  assert.equal(s.length, 2);
  assert.equal(s[0].value, null);
});

test("[stage2] module syntax is refused with a code that says so", () => {
  for (const src of ["name Key", "pub builder B { a: int }", "language L {}", "file F {}", "record R { a: f64 in 0...1 }"]) {
    const r = file(src);
    assert.ok(r.diagnostics.some((d) => d.code === "E006"), src);
    assert.match(r.diagnostics.find((d) => d.code === "E006").message, /stage 2/);
  }
});

test("[tree] every node carries a range and a loc", () => {
  const src = 'bench 1\nuse "a.bench" { f }\n/// d\npub fn f(a: int) -> int {\n  let x = (a + 1) * 2\n  return match x { .a(v) => v, _ => 0 }\n}\n';
  const r = parseBench(src);
  for (const n of nodes(r.tree)) {
    assert.ok(Array.isArray(n.range) && n.range[0] <= n.range[1], n.type);
    assert.ok(n.loc.start.line >= 1 && n.loc.start.column >= 0 && n.loc.end.line >= n.loc.start.line, n.type);
  }
  const fn = r.tree.decls[0];
  assert.deepEqual([fn.loc.start.line, fn.loc.start.column], [4, 0]);
  assert.equal(src.slice(...fn.range).startsWith("pub fn f"), true);
  assert.equal(src.slice(...fn.range).endsWith("}"), true);
});

test("diagnostics have kit/parse's shape", () => {
  const d = parseBench("bench 1\nfn f( {\n").diagnostics[0];
  assert.match(d.code, /^E\d{3}$/);
  assert.equal(d.severity, "error");
  assert.equal(typeof d.message, "string");
  assert.equal(typeof d.tip, "string");
  assert.deepEqual(Object.keys(d.loc), ["start", "end"]);
  assert.equal(d.range.length, 2);
});

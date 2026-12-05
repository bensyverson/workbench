// @ts-nocheck: these tests probe a dynamic tree and print it; the code under test is checked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lex } from "../lexer.js";

const toks = (src) => lex(src).tokens.filter((t) => t.kind !== "eof");
const texts = (src) => toks(src).map((t) => t.text);
const kinds = (src) => toks(src).map((t) => t.kind);

test("[settle.lex-numbers] integers, hex, floats and exponents", () => {
  assert.deepEqual(kinds("12 0xd800 1.5 1e-6 2E3"), ["int", "int", "float", "float", "float"]);
  assert.equal(toks("0xd800")[0].value, 0xd800);
  assert.equal(toks("1e-6")[0].value, 1e-6);
});

test("[settle.lex-numbers] a float has digits on both sides of the dot", () => {
  assert.deepEqual(texts("1.max"), ["1", ".", "max"]);
  assert.deepEqual(kinds("0..<n"), ["int", "punct", "ident"]);
  assert.deepEqual(texts("0..<n"), ["0", "..<", "n"]);
});

test("[settle.lex-numbers] after a dot, digits are a tuple index, never a float", () => {
  assert.deepEqual(texts("t.0.1"), ["t", ".", "0", ".", "1"]);
  assert.deepEqual(kinds("t.0.1"), ["ident", "punct", "int", "punct", "int"]);
  assert.deepEqual(kinds("t?.0"), ["ident", "punct", "int"]);
});

test("[settle.lex-numbers] no underscores in numbers", () => {
  assert.equal(lex("1_000").diagnostics[0].code, "E004");
  assert.equal(lex("0x").diagnostics[0].code, "E004");
});

test("[settle.lex-misc] identifiers and the wildcard", () => {
  assert.deepEqual(kinds("a _x _ A9"), ["ident", "ident", "ident", "ident"]);
});

test("[settle.keywords] reserved words are keywords, others are identifiers", () => {
  assert.deepEqual(kinds("fn let throw core max default inf"), ["kw", "kw", "kw", "kw", "ident", "ident", "ident"]);
});

test("[settle.lex-misc] a line ends with \\n or \\r\\n", () => {
  const t = toks("a\r\nb\nc");
  assert.deepEqual(t.map((x) => x.nl), [false, true, true]);
});

test("[settle.lex-misc] no block comments", () => {
  assert.equal(lex("a /* x */ b").diagnostics[0].code, "E017");
});

test("[lines.comments] // comments are skipped and /// attaches to the next token", () => {
  const t = toks("// hi\n/// one\n/// two\nfn");
  assert.equal(t[0].doc, "one\ntwo");
  assert.equal(toks("/// x\n\nfn")[0].doc, undefined);
});

test("[settle.lex-misc] a /// not directly before a declaration is an ordinary comment", () => {
  assert.equal(toks("/// x\n// y\nfn")[0].doc, "x");
  assert.equal(toks("fn /// x\nfoo")[1].doc, undefined);
});

test("[str.escapes] string escapes and parts", () => {
  const [s] = toks('"a\\n\\{\\}\\"\\\\b"');
  assert.equal(s.kind, "string");
  assert.deepEqual(s.parts.map((p) => p.kind), ["text"]);
  assert.equal(s.parts[0].value, 'a\n{}"\\b');
});

test("[str.escapes] a bad escape is refused", () => {
  assert.equal(lex('"\\q"').diagnostics[0].code, "E003");
});

test("[settle.lex-misc] a string does not span lines", () => {
  assert.equal(lex('"abc\ndef"').diagnostics[0].code, "E002");
  assert.equal(lex('"abc').diagnostics[0].code, "E002");
});

test("[str.interpolation] braces make an expression part", () => {
  const [s] = toks('"a{x + 1}b"');
  assert.deepEqual(s.parts.map((p) => p.kind), ["text", "expr", "text"]);
  assert.deepEqual([s.parts[1].start, s.parts[1].end], [3, 8]);
});

test("[str.fixed][str.commas] a format starts at a colon at bracket depth 0", () => {
  const [s] = toks('"{x:.2}{n:,}{y:,.3}"');
  assert.deepEqual(s.parts.map((p) => p.format), [".2", ",", ",.3"]);
});

test("[settle.lex-misc] a colon inside a bracket belongs to the expression", () => {
  const [s] = toks('"{f(a: 1)}{m[k, default: 0]:.1}"');
  assert.deepEqual(s.parts.map((p) => p.format ?? null), [null, ".1"]);
});

test("[str.any-expr] a string literal may sit inside the braces", () => {
  const [s] = toks('"{xs.join(", ")} and {if a { "\\}" } else { "\\{" }}"');
  assert.deepEqual(s.parts.map((p) => p.kind), ["expr", "text", "expr"]);
});

test("[str.interpolation] a bad format and an unclosed brace are refused", () => {
  assert.equal(lex('"{x:abc}"').diagnostics[0].code, "E012");
  assert.equal(lex('"{x"').diagnostics[0].code, "E002");
});

test("[str.escapes] Char literals take the string escapes and \\'", () => {
  const t = toks("'a' '\\n' '\\'' '\\\\' '\\u'");
  assert.deepEqual(t.slice(0, 4).map((x) => x.value), ["a", "\n", "'", "\\"]);
  assert.equal(lex("'\\q'").diagnostics[0].code, "E003");
});

test("[types.table] a Char literal is exactly one code point", () => {
  assert.equal(toks("'😀'")[0].value, "😀");
  assert.equal(lex("'ab'").diagnostics[0].code, "E002");
  assert.equal(lex("''").diagnostics[0].code, "E002");
});

test("[num.operators][num.wrap-sat-bits] operators lex longest first", () => {
  assert.deepEqual(texts("+% -% *% +| -| ** ..< ?? ?. -> => <= >= == != && || << >> += -= *= /= %="),
    ["+%", "-%", "*%", "+|", "-|", "**", "..<", "??", "?.", "->", "=>", "<=", ">=", "==", "!=", "&&", "||", "<<", ">>", "+=", "-=", "*=", "/=", "%="]);
});

test("positions: every token has offsets, a line from 1 and a column from 0", () => {
  const t = toks("ab\n  cd");
  assert.deepEqual([t[1].start, t[1].end, t[1].line, t[1].column], [5, 7, 2, 2]);
});

test("an unknown character is refused and lexing goes on", () => {
  const r = lex("a @ b");
  assert.equal(r.diagnostics[0].code, "E003");
  assert.deepEqual(r.tokens.filter((t) => t.kind === "ident").map((t) => t.text), ["a", "b"]);
});

test("[settle.lex-misc] a bad escape before a newline does not carry a string or char onto the next line", () => {
  const s = lex('"x\\\nlet B').tokens;
  assert.deepEqual(s.map((t) => t.kind), ["string", "kw", "ident", "eof"]);
  assert.equal(s[1].line, 2);
  const c = lex("'\\\nlet B").tokens;
  assert.deepEqual(c.map((t) => t.kind), ["char", "kw", "ident", "eof"]);
  assert.equal(c[1].line, 2);
  assert.ok(lex('"x\\\nlet B').diagnostics.some((d) => d.code === "E002"));
});

test("[decide.too-big] strings nested in interpolations are scanned to a bounded depth, as in bench-syntax", () => {
  // Huge inputs stay out of the parity capture (scripts/parity records every string lex sees).
  const was = globalThis.__record;
  globalThis.__record = false;
  try {
    for (const n of [300, 5000, 200000]) {
      const src = `${'"{'.repeat(n)}1${'}"'.repeat(n)}`;
      assert.doesNotThrow(() => lex(src), `n = ${n}`);
      assert.ok(lex(src).diagnostics.some((d) => d.code === "E002"), `n = ${n}`);
      assert.doesNotThrow(() => lex('"{'.repeat(n)), `open, n = ${n}`);
    }
    assert.deepEqual(lex(`${'"{'.repeat(150)}1${'}"'.repeat(150)}`).diagnostics, []);
  } finally {
    globalThis.__record = was;
  }
});

test("lexing never throws", () => {
  for (const s of ["", '"', "'", "\\", "\u0000", '"{', '"{"', "0x", '"\\'])
    assert.doesNotThrow(() => lex(s));
});

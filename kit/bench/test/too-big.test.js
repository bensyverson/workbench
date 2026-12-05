// @ts-nocheck: these tests probe a dynamic tree; the code under test is checked.
// [decide.too-big]: a file's tree is never more than 150 levels deep, and every link of a chain
// the parser builds in a loop counts toward that. crates/bench-syntax's tests/depth.rs holds the
// same cases against the Rust parser, over more inputs (the whole corpus, the mutants).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { parseBench } from "../parser.js";
import { treeDepth } from "./helpers.js";

const MAX = 150;
const TIP = "Break this into smaller pieces with `let`.";

// The parity capture records every string kit/bench's tests parse, and these tests parse thousands
// (some huge). They parse quietly; the few `parseBench` calls below stay recorded, so the goldens
// hold the edge of each kind of chain and the Rust parser is held to it.
const quiet = (src) => {
  const was = globalThis.__record;
  globalThis.__record = false;
  try { return parseBench(src); } finally { globalThis.__record = was; }
};
const tooBig = (src) => quiet(src).diagnostics.some((d) => d.code === "E021");
const letOf = (e) => `bench 1\nlet X: int = ${e}\n`;
const inFn = (body) => `bench 1\nfn f() {\n${body}\n}\n`;
const sum = (n) => letOf(Array(n).fill("1").join(" + "));
const posts = (n, link) => letOf("a" + link.repeat(n));
const coalesce = (n) => letOf(Array(n).fill("a").join(" ?? "));
const depthOf = (src) => treeDepth(quiet(src).tree);

test("[decide.too-big] a sum of 149 terms fits and 150 is too big", () => {
  assert.equal(parseBench(sum(149)).ok, true);
  assert.equal(parseBench(sum(150)).diagnostics[0].code, "E021");
  assert.equal(tooBig(sum(149)), false);
  assert.equal(depthOf(sum(149)), 150);
  assert.equal(tooBig(sum(150)), true);
  assert.equal(tooBig(sum(151)), true);
  assert.equal(tooBig(sum(5000)), true);
});

test("[decide.too-big] the refusal is at the expression, with the tip", () => {
  const src = sum(300);
  const d = quiet(src).diagnostics.find((x) => x.code === "E021");
  assert.equal(d.tip, TIP);
  assert.ok(src.slice(d.range[0], d.range[1]).startsWith("1 + 1 + 1"));
  assert.ok(d.range[1] - d.range[0] > 100);
});

test("[decide.too-big] a long postfix chain is refused, a shorter one is not", () => {
  assert.equal(parseBench(posts(148, ".b")).ok, true);
  assert.equal(parseBench(posts(149, ".b")).diagnostics[0].code, "E021");
  for (const link of [".b", "?.b", "()", "[0]"]) {
    assert.equal(tooBig(posts(20, link)), false, link);
    assert.equal(tooBig(posts(148, link)), false, link);
    assert.equal(tooBig(posts(149, link)), true, link);
    assert.equal(tooBig(posts(400, link)), true, link);
  }
});

test("[decide.too-big] a long ?? chain is refused", () => {
  assert.equal(parseBench(coalesce(151)).diagnostics[0].code, "E021");
  assert.equal(tooBig(coalesce(20)), false);
  assert.equal(tooBig(coalesce(151)), true);
  assert.equal(tooBig(coalesce(2000)), true);
});

test("[decide.too-big] chains under and inside each other add up", () => {
  const half = 80;
  assert.equal(tooBig(letOf(`a${".b".repeat(half)}${" + 1".repeat(half)}`)), true, "a postfix chain at the left end of a sum");
  assert.equal(tooBig(letOf(`f(${Array(half).fill("1").join(" + ")})${".b".repeat(half)}`)), true, "a sum in an argument");
  assert.equal(tooBig(letOf(`(${Array(half).fill("1").join(" + ")})${".b".repeat(half)}`)), true, "a sum in parentheses");
  assert.equal(tooBig(letOf(`((a) => { return a })${".b".repeat(100)}`)), false);
});

test("[decide.too-big] chains in other constructs stop at the cap, and what is not refused is in bounds", () => {
  const b = (k) => ".b".repeat(k);
  const ix = (k) => "[0]".repeat(k);
  const plus = (k) => " + 1".repeat(k);
  const templates = [
    (k) => `(a) => { return ((x) => a[f(a)${b(k / 3 | 0)}]${ix(k / 3 | 0)}${plus(k / 3 | 0)})(a) }`,
    (k) => `((x) => a${b(k / 2 | 0)})(a)${plus(k / 2 | 0)}`,
    (k) => `-f(-f(a${b(k / 2 | 0)})${b(k / 2 | 0)})`,
    (k) => `f(a[a${b(k / 3 | 0)}]${ix(k / 3 | 0)})${plus(k / 3 | 0)}`,
    (k) => `f("{a${b(k / 2 | 0)}}")${plus(k / 2 | 0)}`,
    (k) => `1${" + f(a)".repeat(k)}`,
    (k) => `f(a${b(k / 2 | 0)})${"(a)".repeat(k / 2 | 0)}`,
    (k) => `(a) => { return a${b(k / 2 | 0)} }${plus(k / 2 | 0)}`,
    (k) => `a[a${b(k / 3 | 0)} ?? a]${ix(k / 3 | 0)}`,
  ];
  templates.forEach((t, i) => {
    let fired = false;
    for (let k = 0; k < 320; k += 1) {
      const src = inFn(`let x = ${t(k)}`);
      if (tooBig(src)) fired = true;
      else assert.ok(depthOf(src) <= MAX, `template ${i}, k = ${k}`);
    }
    assert.ok(fired, `template ${i} never reached the cap`);
  });
});

test("[decide.too-big] a long run of ? on a type and a long else-if chain are refused", () => {
  const opt = (n, q) => `bench 1\nlet X: int${q.repeat(n)} = 1\n`;
  const elseIf = (n) => inFn(`if a { 1 }${" else if a { 1 }".repeat(n)}`);
  const elseIfExpr = (n) => inFn(`let x = if a { 1 }${" else if a { 1 }".repeat(n)} else { 2 }`);
  for (const q of ["?", "??"]) {
    assert.equal(tooBig(opt(20, q)), false, q);
    assert.equal(tooBig(opt(3000, q)), true, q);
  }
  assert.equal(tooBig(opt(148, "?")), false);
  assert.equal(depthOf(opt(148, "?")), 150);
  assert.equal(tooBig(opt(149, "?")), true);
  assert.equal(tooBig(opt(74, "??")), false);
  assert.equal(tooBig(opt(75, "??")), true);
  for (const make of [elseIf, elseIfExpr]) {
    assert.equal(tooBig(make(60)), false);
    assert.ok(depthOf(make(60)) <= MAX);
    assert.equal(tooBig(make(120)), false);
    assert.equal(tooBig(make(160)), true);
    assert.equal(tooBig(make(3000)), true);
  }
  for (const n of [140, 143, 144, 145, 146, 147, 148, 150, 152, 400]) {
    for (const src of [opt(n, "?"), opt(n, "??"), elseIf(n), elseIfExpr(n)]) {
      if (!tooBig(src)) assert.ok(depthOf(src) <= MAX, `n = ${n}: ${src.slice(0, 40)}`);
    }
  }
});

test("[decide.too-big] no parsed tree is deeper than the cap: the corpus and every shape of nesting", () => {
  const legs = new URL("../../../scripts/bench-lang-trial/legs/", import.meta.url);
  const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(new URL(`${e.name}/`, dir)) : e.name.endsWith(".bench") ? [new URL(e.name, dir)] : []));
  const files = walk(legs);
  assert.ok(files.length >= 60);
  for (const f of files) assert.ok(depthOf(readFileSync(f, "utf8")) <= MAX, f.pathname);
  const shapes = (n) => {
    const nest = (open, close) => letOf(`${open.repeat(n)}1${close.repeat(n)}`);
    const fnest = (open, close) => inFn(`let x = ${open.repeat(n)}1${close.repeat(n)}`);
    return [
      sum(n), posts(n, ".b"), posts(n, "[0]"), posts(n, "()"), coalesce(n),
      nest("(", ")"), nest("[", "]"), nest("-", ""), nest("!", ""), nest("try ", ""), nest("a ** ", ""),
      fnest("f(", ")"), fnest("(a) => ", ""), fnest("(a) => { return ", " }"), fnest("if a { ", " } else { 1 }"),
      fnest("match a { .b => ", " }"), fnest("[1: ", "]"), fnest('"{', '}"'),
      inFn("if a {\n".repeat(n) + "}".repeat(n)),
      inFn("while a {\n".repeat(n) + "}".repeat(n)),
      inFn("for i in 0 ..< 1 {\n".repeat(n) + "}".repeat(n)),
      inFn("match a {\n.b => {\n".repeat(n) + "}}".repeat(n)),
      inFn(`let x = ${"a.b + ".repeat(n)}`),
      `bench 1\nlet X: ${"[".repeat(n)}int${"]".repeat(n)}\n`,
      `bench 1\nlet X: ${"(int, ".repeat(n)}int\n`,
    ];
  };
  for (const n of [1, 2, 3, 50, 74, 75, 76, 100, 148, 149, 150, 151, 152, 400]) {
    for (const src of shapes(n)) assert.ok(depthOf(src) <= MAX, `n = ${n}: ${src.slice(0, 60)}`);
  }
});

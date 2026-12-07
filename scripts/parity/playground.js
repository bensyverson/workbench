// Goldens for the playground as a Bench workbench (examples/playground): the JavaScript playground's `analyze` (the one
// function its runtime calls) over every starter example and a set of edge cases, written for
// crates/wb-core/tests/it/playground_parity.rs. A case is the person's settings; its answer is the analysis the views draw.
//
// Not compared, by design (the Rust test says why): `budget` (the Bench playground's step budget is 400,000, the original's
// 3,000,000, since one host budget of 10,000,000 steps covers a whole step of the run) and the cases `nesting` and
// `recursion` mark, where the host's call depth (372) stops a Bench parse or evaluation earlier than the original's
// JavaScript stack.
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { canonical, sha256 } from "../../kit/build/index.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const play = join(root, "examples/gallery/playground/langplay");
const catalog = JSON.parse(readFileSync(join(play, "data/languages.json"), "utf8")).languages;
const grammarOf = (/** @type {string} */ id) => readFileSync(join(play, "data", `${id}.peg`), "utf8");

/**
 * @typedef {{ name: string, language: string, example: number, grammar: string, source: string, depth: number, simplify: boolean, selected: number, edge?: string }} Case
 */

/** @returns {Case[]} */
function cases() {
  /** @type {Case[]} */
  const out = [];
  for (const l of catalog) {
    l.samples.forEach((/** @type {any} */ s, /** @type {number} */ i) => {
      out.push({ name: `${l.id} ${i}: ${s.title}`, language: l.id, example: i, grammar: s.grammar ?? grammarOf(l.id), source: s.source, depth: 24, simplify: true, selected: -1, ...(l.id === "lisp" && i === 5 ? { edge: "recursion" } : {}) });
    });
  }
  const calc = catalog[0].samples[0];
  const own = (/** @type {string} */ name, /** @type {string} */ language, /** @type {string} */ source, /** @type {string | undefined} */ grammar, /** @type {string | undefined} */ edge) =>
    out.push({ name, language, example: 0, grammar: grammar ?? grammarOf(language), source, depth: 24, simplify: true, selected: -1, ...(edge ? { edge } : {}) });
  // the view settings: depth, folding and a chosen node
  /** @type {[number, boolean, number][]} */
  const settings = [[3, true, -1], [3, false, -1], [1, true, -1], [24, false, 5], [24, true, 99999], [24, true, 12]];
  for (const [depth, simplify, selected] of settings) {
    out.push({ name: `calc 0 at depth ${depth}, fold ${simplify}, node ${selected}`, language: "calc", example: 0, grammar: grammarOf("calc"), source: calc.source, depth, simplify, selected });
  }
  // empty and blank texts
  for (const id of ["calc", "lisp", "json", "logic", "bf", "own"]) own(`${id}: an empty source`, id, "", undefined, undefined);
  own("calc: a blank source", "calc", "  \n\t \n", undefined, undefined);
  own("json: a blank source", "json", " \r\n ", undefined, undefined);
  own("own: an empty grammar", "own", "x", "", undefined);
  own("own: a grammar of comments", "own", "x", "# nothing\n\n# here\n", undefined);
  // awkward text
  own("calc: CRLF line ends", "calc", "let x = 1\r\nx + 1\r\n", undefined, undefined);
  own("calc: an error after CRLF", "calc", "1 +\r\n(2", undefined, undefined);
  own("calc: a tab before the error", "calc", "let\tx = (1 +\t2", undefined, undefined);
  own("json: an emoji and a trailing comma", "json", '["\u{1F600}", 1,]', undefined, undefined);
  own("json: an emoji string", "json", '{"k\u{1F600}": "\u{1F600}\u{1F600}"}', undefined, undefined);
  own("own: an emoji", "own", "hello \u{1F600}!", undefined, undefined);
  own("calc: a long line", "calc", Array.from({ length: 400 }, (_, i) => String(i)).join(" + "), undefined, undefined);
  own("calc: a long line with an error", "calc", `${Array.from({ length: 300 }, (_, i) => String(i)).join(" + ")} + * 2`, undefined, undefined);
  own("json: wide", "json", `[${Array.from({ length: 200 }, (_, i) => i).join(", ")}]`, undefined, undefined);
  // grammar mistakes, each by itself
  const bad = {
    "an undefined rule": "Start = Missing",
    "an unclosed literal": 'Start = "abc',
    "an unclosed class": "Start = [abc",
    "an empty class": "Start = []",
    "a backwards range": "Start = [z-a]",
    "a duplicate rule": 'Start = "a"\nStart = "b"',
    "left recursion": 'Start = Start "a" / "b"',
    "indirect left recursion": 'Start = A\nA = B "x"\nB = A / "y"',
    "a repeat of nothing": 'Start = ("a"?)* "b"',
    "an unused rule": 'Start = "a"\nUnused = "b"',
    "a stray continuation": '  "a"\nStart = "b"',
    "no equals": "Start",
    "a rule not starting with a name": '"a" = "b"',
    "an unknown escape": 'Start = "a\\q"',
    "an unknown class escape": "Start = [\\q]",
    "an unexpected character": "Start = $",
    "an unclosed group": 'Start = ("a" "b"',
    "an extra paren": 'Start = "a")',
    "a bad rule after a good one": 'Start = "a"\nOops = = "b"',
    "an empty alternative": 'Start = "a" / ',
    "both kinds of errors": 'Start = Missing "a\nOther = [',
  };
  for (const [k, g] of Object.entries(bad)) own(`grammar: ${k}`, "own", "a", g, undefined);
  own("grammar: nullable through a rule", "own", "b", 'Start = N* "b"\nN = "a"?', undefined);
  own("grammar: arrow and indented continuation", "own", "ab", 'Start <- A\n  B\nA <- "a"\nB <- "b"', undefined);
  // limits, each stopped by a stated budget (the messages differ in number: see `edge`); the parse budget is a setting of
  // the Bench playground, tested in playground_complete.rs
  own("bf: a loop that never ends (the cases above)", "bf", "+[]", undefined, undefined);
  own("lisp: a very long list", "lisp", `(list ${Array.from({ length: 100 }, (_, i) => i).join(" ")})`, undefined, undefined);
  own("calc: nesting 20", "calc", `${"(".repeat(20)}1${")".repeat(20)}`, undefined, undefined);
  own("calc: nesting 200", "calc", `${"(".repeat(200)}1${")".repeat(200)}`, undefined, "nesting");
  own("json: nesting 30", "json", `${"[".repeat(30)}${"]".repeat(30)}`, undefined, undefined);
  own("json: nesting 300", "json", `${"[".repeat(300)}${"]".repeat(300)}`, undefined, "nesting");
  own("lisp: nesting 15", "lisp", `${"(list ".repeat(15)}1${")".repeat(15)}`, undefined, undefined);
  own("lisp: nesting 150", "lisp", `${"(list ".repeat(150)}1${")".repeat(150)}`, undefined, "nesting");
  // evaluators: each message once
  own("calc: names", "calc", "x", undefined, undefined);
  own("calc: a function used as a number", "calc", "sqrt", undefined, undefined);
  own("calc: a number called", "calc", "let a = 1\na(2)", undefined, undefined);
  own("calc: wrong arity", "calc", "fn f(a) = a\nf(1, 2)", undefined, undefined);
  own("calc: duplicate parameter", "calc", "fn f(a, a) = a\nf(1, 2)", undefined, undefined);
  own("calc: last is a let", "calc", "let a = 1", undefined, undefined);
  own("calc: last is a fn", "calc", "fn f(a) = a", undefined, undefined);
  own("calc: sqrt, min and max", "calc", "sqrt(2) + min(3, 1, 2) * max(4, 5)", undefined, undefined);
  own("calc: sqrt arity", "calc", "sqrt(1, 2)", undefined, undefined);
  own("calc: min arity", "calc", "min(1)", undefined, undefined);
  own("calc: not finite", "calc", "10 ^ 400", undefined, undefined);
  own("calc: unary and exponent signs", "calc", "-2 ^ -2 + 2 ^ -1 - -3", undefined, undefined);
  own("calc: a function calling itself", "calc", "fn f(n) = f(n)\nf(1)", undefined, "recursion");
  own("calc: fractions", "calc", "0.1 + 0.2", undefined, undefined);
  own("calc: another start rule", "calc", "1 + 2", grammarOf("calc").replace("Program  =", "Prog  ="), undefined);
  own("lisp: define and call", "lisp", "(define x 3)\n(define (sq n) (* n n))\n(sq x)\n(let ((a 1) (b 2)) (+ a b))\n'(1 2 3)\n(if #f 1)\n(and 1 2)\n(or #f 3)\n(begin 1 2)", undefined, undefined);
  own("lisp: strings", "lisp", '(string-append "a\\n" "b\\"c")\n"x\\ty"', undefined, undefined);
  own("lisp: errors in turn", "lisp", "(car '())", undefined, undefined);
  own("lisp: unbound", "lisp", "(foo 1)", undefined, undefined);
  own("lisp: not a function", "lisp", "(1 2)", undefined, undefined);
  own("lisp: arity", "lisp", "((lambda (a b) a) 1)", undefined, undefined);
  own("lisp: bad define", "lisp", "(define 1 2)", undefined, undefined);
  own("lisp: bad let", "lisp", "(let (1) 2)", undefined, undefined);
  own("lisp: bad params", "lisp", "(lambda (1) 2)", undefined, undefined);
  own("lisp: division", "lisp", "(/ 1 0)", undefined, undefined);
  own("lisp: mod and compare", "lisp", "(mod -7 3)\n(< 1 2)\n(= 2 2)\n(not #f)\n(null? '())\n(length '(1 2))\n(cdr '(1 2))\n(cons 1 '(2))\n(sqrt 16)\n(abs -3)", undefined, undefined);
  own("lisp: no forms", "lisp", "; only a comment", undefined, undefined);
  own("lisp: runaway work", "lisp", "(define (loop n) (loop (+ n 1)))\n(loop 0)", undefined, "recursion");
  own("json: a string with escapes", "json", '"a\\u0041\\n\\t\\"b"', undefined, undefined);
  own("json: repeated keys twice", "json", '{"a": 1, "a": 2, "b": {"a": 1, "a": 2}, "b": 3}', undefined, undefined);
  own("json: another start rule", "json", "1", grammarOf("json").replace("Json    =", "Doc    ="), undefined);
  own("json: nested empty", "json", '{"a": {}, "b": [], "c": [[], {}]}', undefined, undefined);
  own("json: a long document is cut", "json", `[${Array.from({ length: 200 }, (_, i) => `{"k": ${i}}`).join(",")}]`, undefined, undefined);
  own("logic: seven variables", "logic", "a & b & c & d & e & f & g", undefined, undefined);
  own("logic: a tautology and constants", "logic", "(a | !a) & true & 1", undefined, undefined);
  own("logic: iff chain", "logic", "a <-> b <-> c", undefined, undefined);
  own("bf: off the left end", "bf", "<", undefined, undefined);
  own("bf: off the right end", "bf", "+[>+]", undefined, undefined);
  own("bf: output control characters", "bf", "+++++++++++++++++++++++++++++++++++++.>,.", undefined, undefined);
  own("bf: wraps", "bf", "-.+.", undefined, undefined);
  own("bf: nothing at all", "bf", "", undefined, undefined);
  own("bf: only comments", "bf", "hello", undefined, undefined);
  return out;
}

/** The JavaScript dialect's `text(state)`, over the state the runtime would have after analyze. */
function textOf(/** @type {any} */ state, /** @type {number} */ sampleCount) {
  const lines = [];
  lines.push(`language: ${state.language}; example ${state.example + 1} of ${sampleCount}`);
  if (!state.grammarOk) {
    lines.push("grammar: not usable");
    for (const p of state.problems) if (p.severity === "error") lines.push(`  line ${p.line}: ${p.message}`);
  } else {
    const warnings = state.problems.length;
    lines.push(warnings > 0 ? `grammar: ok, ${warnings} warning${warnings === 1 ? "" : "s"}` : "grammar: ok");
    if (state.gaveUp !== "") lines.push(`parse: ${state.gaveUp}`);
    else if (state.parsed) lines.push(`parse: ok, ${state.nodeCount} nodes, ${state.steps} steps`);
    else lines.push(`parse error at line ${state.errorLine}, column ${state.errorColumn}: ${state.errorMessage}`);
    if (state.evalState === "ok") lines.push(`result: ${state.result}`);
    else if (state.evalState === "error") lines.push(`cannot evaluate: ${state.evalMessage}`);
    else if (state.evalState === "none") lines.push(state.evalMessage);
  }
  if (state.selInfo !== "") lines.push(`selected: ${state.selInfo}`);
  return lines.join("\n");
}

/** A long list is kept as its length and the sha256 of its canonical text, so the golden stays readable. */
function sized(/** @type {unknown[]} */ list) {
  return list.length <= 150 ? list : { count: list.length, sha256: sha256(canonical(list)) };
}

export async function playgroundGoldens() {
  // loaded as the other ports' originals are (bench-ports.js): the gallery's JavaScript is not part of the type check
  const { analyze } = await import(join(play, "analyze.js"));
  const data = cases().map((c) => {
    const a = analyze({ language: c.language, source: c.source, grammar: c.grammar, depth: c.depth, simplify: c.simplify, selected: c.selected });
    const sampleCount = catalog.find((/** @type {any} */ l) => l.id === c.language).samples.length;
    const { budget, evalOk, ...analysis } = a;
    const text = textOf({ ...c, ...a }, sampleCount);
    return { name: c.name, language: c.language, example: c.example, grammar: c.grammar, source: c.source, depth: c.depth, fold: c.simplify, selected: c.selected, ...(c.edge ? { edge: c.edge } : {}), analysis: { ...analysis, rows: sized(analysis.rows), segments: sized(analysis.segments), resultLines: sized(analysis.resultLines), ruleStats: sized(analysis.ruleStats) }, text };
  });
  return { "crates/wb-core/tests/golden/playground.json": data };
}

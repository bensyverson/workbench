// The Playground trial's checker: the reference leg passes it, and each broken variant fails with the code meant for it.

import { test } from "node:test";
import assert from "node:assert/strict";
import { checkLeg } from "../checker/leg.js";
import { legWith, codesOf } from "../test/leg-fixture.js";

/** Phases that run fast: the others are named in the test that needs them. */
const FAST = ["static", "load", "table", "grammars", "views", "report"];

test("the reference leg passes every phase but the child process's", async () => {
  const r = await checkLeg(await legWith(), { phases: FAST });
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  assert.equal(r.ok, true);
  assert.ok(r.notes.some((n) => /kit gap \(reported\): GAP-source-view/.test(n)), r.notes.join("\n"));
});

test("T100: a folder with no workbench.js", async () => {
  const dir = await legWith();
  const { rmSync } = await import("node:fs");
  rmSync(`${dir}/workbench.js`);
  const r = await checkLeg(dir, { phases: ["static", "load"] });
  assert.deepEqual(codesOf(r), ["T100"]);
});

test("T110: a network call in a package file is refused, though the kit loads it", async () => {
  const dir = await legWith([{ file: "calc/evaluate.js", from: "export class EvalError", to: "export const later = () => fetch(\"http://example.com\");\nexport class EvalError" }]);
  const r = await checkLeg(dir, { phases: ["static", "load"] });
  assert.deepEqual(codesOf(r), ["T110"]);
});

test("T121: a value output the checker reads is missing", async () => {
  const dir = await legWith([
    { file: "calc/calc.dialect.js", from: '      errorColumn: { seam: "f64", from: "errorColumn", note: "the parse error\'s column from 1, 0 when none" },\n', to: "" },
  ]);
  const r = await checkLeg(dir, { phases: ["static", "load"] });
  assert.deepEqual(codesOf(r), ["T121"]);
});

test("T140: the evaluator drops a unary minus", async () => {
  const dir = await legWith([{ file: "calc/evaluate.js", from: 'text(n).startsWith("-") ? -ev(n.kids[0], env, depth) : ev(n.kids[0], env, depth)', to: "ev(n.kids[0], env, depth)" }]);
  const r = await checkLeg(dir, { phases: ["static", "load", "table"] });
  assert.deepEqual(codesOf(r), ["T140"]);
});

test("T142: an error reported one column early", async () => {
  const dir = await legWith([{ file: "calc/peg.js", from: "column: before[before.length - 1].length + 1", to: "column: before[before.length - 1].length" }]);
  const r = await checkLeg(dir, { phases: ["static", "load", "table"] });
  assert.deepEqual(codesOf(r), ["T142"]);
});

test("T150: a runtime that ignores the grammar Control", async () => {
  const dir = await legWith([{ file: "calc/calc.runtime.js", from: "const gram = inputs.grammar.length ? inputs.grammar[inputs.grammar.length - 1].value : state.grammar;", to: "const gram = state.grammar;" }]);
  const r = await checkLeg(dir, { phases: ["static", "load", "grammars"] });
  assert.ok(codesOf(r).includes("T150"), codesOf(r).join());
});

test("T152: a grammar that does not parse stops the part", async () => {
  const dir = await legWith([{ file: "calc/calc.runtime.js", from: "function compute(source, grammar) {", to: "function compute(source, grammar) {\n  if (grammar.startsWith('this is')) throw new TypeError('not a grammar');" }]);
  const r = await checkLeg(dir, { phases: ["static", "load", "grammars"] });
  assert.ok(codesOf(r).includes("T152"), codesOf(r).join());
});

test("T160: a view that shows the same text whatever the source", async () => {
  const dir = await legWith([{ file: "calc/calc-ast.js", from: 'return ui.col({ pad: 8, scroll: true, height: "fill" }, ...s.ast.map((n, i) => ui.text(`${"  ".repeat(Math.min(n.depth, 40))}${n.rule}${n.text ? ` ${JSON.stringify(n.text)}` : ""}`, { key: `n${i}` })));', to: 'return ui.col({ pad: 8 }, ui.text("a tree", {}));' }]);
  const r = await checkLeg(dir, { phases: ["static", "load", "views"] });
  assert.ok(codesOf(r).includes("T160"), codesOf(r).join());
});

test("T180: a REPORT.md missing a section", async () => {
  const dir = await legWith([{ file: "REPORT.md", from: "## 7. What I guessed", to: "## 7. Nothing" }]);
  const r = await checkLeg(dir, { phases: ["static", "load", "report"] });
  assert.deepEqual(codesOf(r), ["T180"]);
});

test("T190: a kit gap that is unmet and not reported", async () => {
  const dir = await legWith([{ file: "REPORT.md", from: "GAP-source-view", to: "something else" }]);
  const r = await checkLeg(dir, { phases: ["static", "load", "views", "report"] });
  assert.deepEqual(codesOf(r), ["T190"]);
});

test("a gap that is unmet and reported passes with a note; unreported, it is a T190", async () => {
  const narrow = { file: "calc/calc.ui.js", from: "lines: 6, max: 4000", to: "lines: 6, max: 1000" };
  const unreported = await checkLeg(await legWith([narrow]), { phases: ["static", "load", "views", "report"] });
  assert.deepEqual(codesOf(unreported), ["T190"]);
  assert.match(unreported.diagnostics.find((d) => d.code === "T190")?.message ?? "", /GAP-capacity.*max is 1000/);
  const reported = await checkLeg(await legWith([narrow, { file: "REPORT.md", from: "GAP-source-view:", to: "GAP-capacity: the source Control would not take more than 1,000 here.\n\nGAP-source-view:" }]), { phases: ["static", "load", "views", "report"] });
  assert.deepEqual(codesOf(reported), []);
  assert.ok(reported.notes.some((n) => /kit gap \(reported\): GAP-capacity/.test(n)), reported.notes.join("\n"));
});

test("a render view with a native text input bound to the source meets GAP-source-view", async () => {
  const view = 'export function render(snapshot) {\n  const esc = (t) => String(t).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");\n  return `<div><textarea wb-control="source" maxlength="4000">${esc(snapshot.state.source)}</textarea></div>`;\n}\n';
  const dir = await legWith([
    { file: "calc/calc.ui.js", from: '    result: { panel: "./calc-result.js", label: "Result" },', to: '    result: { panel: "./calc-result.js", label: "Result" },\n    src: { render: "./calc-src.js", label: "Source" },' },
    { file: "calc/wb-package.json", from: '    "calc-result.js"\n  ]', to: '    "calc-result.js",\n    "calc-src.js"\n  ]' },
  ], { add: { "calc/calc-src.js": view } });
  const r = await checkLeg(dir, { phases: ["static", "load", "views", "report"] });
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  assert.ok(r.notes.includes("kit gap met: GAP-source-view"), r.notes.join("\n"));
});

test("T170: a parser with no memo and no work bound does not come back from a backtracking grammar", async () => {
  const dir = await legWith([{ file: "calc/peg.js", from: "    memo.set(key, out);\n", to: "" }, { file: "calc/peg.js", from: "export const BUDGET = 3_000_000;", to: "export const BUDGET = Infinity;" }]);
  const r = await checkLeg(dir, { phases: ["static", "load", "pathological"], budgetMs: 700 });
  assert.ok(codesOf(r).includes("T170"), codesOf(r).join());
});

test("the reference leg's pathological inputs finish inside the budget", async () => {
  const r = await checkLeg(await legWith(), { phases: ["static", "load", "pathological"] });
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
});

test("a leg that shares the two Controls by written wires passes too", async () => {
  const dir = await legWith([
    { file: "workbench.js", from: 'import { workbench } from "kit/workbench";', to: 'import { workbench, page } from "kit/workbench";' },
    { file: "workbench.js", from: '.clock("none")', to: '.wire(page.out.source, playground.in.source)\n    .wire(page.out.grammar, playground.in.grammar)\n    .clock("none")' },
  ]);
  const codes = codesOf(await checkLeg(dir));
  assert.ok(!codes.includes("T120"), codes.join(", "));
});

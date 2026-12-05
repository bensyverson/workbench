// The strings trial's checker: each reference solution (under fixtures/, which no leg is given) passes, and the
// refusals the checker exists for fail with the code meant for them. Only two behavior refusals run here; the full set
// is prerelease/strings-trial.prerelease.js (the fast suite is at its budget).

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { checkLeg } from "../checker/leg.js";
import { blank, scanFiles } from "../checker/scan.js";
import { oracleP } from "../checker/oracle-p.js";
import { oracleG } from "../checker/oracle-g.js";
import { legWith, codesOf, SCAFFOLD } from "../test/leg-fixture.js";

/** The text scan on one file of a given role. @param {string} text @param {"runtime" | "module" | "workbench"} [role] */
const hits = (text, role = "runtime") => scanFiles([{ file: "f.js", text, role }]).text.map((h) => h.what);

test("R1's scan names every way to read text, and ignores comments and strings", () => {
  assert.deepEqual(hits("a.split(' ')"), [".split("]);
  for (const call of ["s.charCodeAt(0)", "s.codePointAt(0)", "s.match(x)", "s.indexOf('a')", "s.replace(a, b)", "s.test(x)", "s.normalize()"]) assert.equal(hits(call).length, 1, call);
  assert.deepEqual(hits("new RegExp('a')"), ["RegExp"]);
  assert.deepEqual(hits("const r = /[a-z]+/g;"), ["a regular expression literal"]);
  assert.deepEqual(hits("JSON.parse(text)"), ["JSON.parse"]);
  assert.deepEqual(hits("// s.split(' ')\nconst x = 'a.split(b)'; /* s.indexOf(1) */"), []);
  assert.deepEqual(hits("const t = `${s.split(',')}`;"), [".split("]);
  assert.deepEqual(hits("const half = a / b / c;"), []);
  assert.deepEqual(hits("xs.slice(0, 3)", "runtime"), [".slice("], "a runtime may not slice");
  assert.deepEqual(hits("xs.slice(0, 3)", "module"), [], "a panel may cut a list to fit");
  assert.deepEqual(hits("s.split(' ')", "module"), [".split("], "but not split a string");
  assert.equal(blank("a // b\n'c'").split("\n").length, 2, "blanking keeps the lines");
});

test("the oracles agree with the language the tasks state", () => {
  assert.deepEqual(oracleP("1 + 2 * 3"), { parsed: true, ok: true, value: 7 });
  assert.deepEqual(oracleP("2 ^ 3 ^ 2"), { parsed: true, ok: true, value: 512 });
  assert.deepEqual(oracleP("-2 ^ 2"), { parsed: true, ok: true, value: -4 });
  assert.deepEqual(oracleP("let a = 4\nlet b = a * 2\nb + a"), { parsed: true, ok: true, value: 12 });
  assert.deepEqual(oracleP(""), { parsed: false, line: 1, column: 1, offending: "" });
  assert.deepEqual(oracleP("let a = 1\n2 +* 3"), { parsed: false, line: 2, column: 4, offending: "" });
  assert.deepEqual(oracleP("1 + # \u{1F600}"), { parsed: false, line: 1, column: 9, offending: "" }, "columns count UTF-16 code units");
  assert.deepEqual(oracleP("1 + \u{1F600}"), { parsed: false, line: 1, column: 5, offending: "\u{1F600}" });
  const advances = Array.from({ length: 128 }, (_, c) => (c === 32 ? 0.25 : c === 97 ? 1 : 0.5));
  assert.deepEqual(oracleG("a  b\u{1F600}", advances, 2), { total: 1.25 + 0.5 + 2, words: [{ text: "a", start: 0, width: 1, x: 0 }, { text: "b\u{1F600}", start: 3, width: 2.5, x: 1.25 }] });
  assert.deepEqual(oracleG("   ", advances, 2).words, []);
});

test("R1: a split in the runtime is refused by the static scan, whatever the lambda does", async () => {
  const dir = await legWith("p", [{ file: "exprlang/exprlang.runtime.js", from: "const answer = (source, kernels) => {", to: "const answer = (source, kernels) => {\n  const parts = source.split(\"\\n\");" }]);
  const r = await checkLeg(dir, "p", { phases: ["static"] });
  assert.deepEqual(codesOf(r), ["ST120"]);
  assert.match(r.diagnostics[0].message, /exprlang\/exprlang\.runtime\.js reads text with \.split\(/);
});

test("task P: the reference solution passes every phase, and a deep program that the kit stops is a note", async () => {
  const r = await checkLeg(await legWith("p"), "p");
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  assert.ok(r.notes.some((n) => /checked \d+ sources/.test(n)), r.notes.join("\n"));
  assert.ok(r.notes.some((n) => /1,900-term power chain stopped the part with N015/.test(n)), r.notes.join("\n"));
});

test("task G: the reference solution passes every phase", async () => {
  const r = await checkLeg(await legWith("g"), "g");
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
});

test("ST140: a parser that gives * and + one precedence is wrong on the first row", async () => {
  const dir = await legWith("p", [{ file: "workbench.js", from: "if (t.v === 42 || t.v === 47) return 2;", to: "if (t.v === 42 || t.v === 47) return 1;" }]);
  const r = await checkLeg(dir, "p", { phases: ["static", "load", "behavior"] });
  assert.ok(codesOf(r).includes("ST140"), codesOf(r).join());
  assert.match(r.diagnostics.find((d) => d.code === "ST140")?.message ?? "", /"1 \+ 2 \* 3" is 7 and the value output is 9/);
});

test("ST172: a layout with the table copied into the runtime passes with the shipped table and fails with another", async () => {
  const table = JSON.parse(readFileSync(`${SCAFFOLD("g")}/wordlay/advances.json`, "utf8"));
  const dir = await legWith("g", [{ file: "wordlay/wordlay.runtime.js", from: "kernels.layout(text, files.advances.advances, files.advances.fallback)", to: `kernels.layout(text, ${JSON.stringify(table.advances)}, ${table.fallback})` }]);
  const r = await checkLeg(dir, "g", { phases: ["static", "load", "behavior", "table"] });
  // the scaffold writes the page wire, which since auto-wiring is the kit's warning S130
  assert.deepEqual(codesOf(r).filter((c) => c !== "S130"), ["ST172"]);
  assert.match(r.diagnostics.find((d) => d.code === "ST172")?.message ?? "", /another advance table/);
});

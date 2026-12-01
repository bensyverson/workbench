// The strings trial's checker, the rest of its refusals: one broken variant of a reference solution for each code. The
// fast suite holds the reference passes and two of these (test/check.test.js); this file is the sweep.
// Run: node --import ./kit/test/verify-lowering.js --test scripts/strings-trial/prerelease/strings-trial.prerelease.js

import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { checkLeg } from "../checker/leg.js";
import { legWith, codesOf, SCAFFOLD } from "../test/leg-fixture.js";

/** @type {Array<{ name: string, task: "p" | "g", code: string, edits: Array<{ file: string, from: string, to: string }>, options?: any, phases?: string[] }>} */
const VARIANTS = [
  { name: "a network call in the runtime", task: "p", code: "ST110", phases: ["static"], edits: [{ file: "exprlang/exprlang.runtime.js", from: "const answer = (source, kernels) => {", to: "const answer = (source, kernels) => {\n  fetch(\"http://example.com\");" }] },
  { name: "a dialect whose slot is not in the CPU tier", task: "p", code: "ST121", edits: [{ file: "exprlang/exprlang.dialect.js", from: ', space: "calc", tier: "cpu" }', to: ', space: "calc" }' }] },
  { name: "a missing value output", task: "p", code: "ST130", edits: [{ file: "exprlang/exprlang.dialect.js", from: '      message: { seam: "str", from: "message", note: "why it did not parse or evaluate, else an empty string" },\n', to: "" }] },
  { name: "an error column one too early", task: "p", code: "ST142", edits: [{ file: "workbench.js", from: "return [line, offset - start + 1];", to: "return [line, offset - start];" }] },
  { name: "a syntax error message that names no character", task: "p", code: "ST143", edits: [{ file: "workbench.js", from: 'return "unexpected " + fromUtf16Codes(cs, t.s, t.e);', to: 'return "unexpected token";' }] },
  { name: "a nesting limit under the required depth", task: "p", code: "ST150", edits: [{ file: "workbench.js", from: "const MAX_DEPTH = 105;", to: "const MAX_DEPTH = 50;" }] },
  { name: "a tokenizer that never moves past a space", task: "p", code: "ST151", edits: [{ file: "workbench.js", from: "      i = i + 1;\n    } else if (c === 35) {", to: "    } else if (c === 35) {" }] },
  { name: "a missing REPORT.md", task: "p", code: "ST180", edits: [], options: { report: null } },
  { name: "an indexOf in the runtime", task: "g", code: "ST120", phases: ["static"], edits: [{ file: "wordlay/wordlay.runtime.js", from: "const answer = (text, kernels, files) => {", to: "const answer = (text, kernels, files) => {\n  const first = text.indexOf(\" \");" }] },
  { name: "a missing value output", task: "g", code: "ST130", edits: [{ file: "wordlay/wordlay.dialect.js", from: '      count: { seam: "f64", from: "count", note: "the number of words" },\n', to: "" }] },
  { name: "a tab that separates words", task: "g", code: "ST170", edits: [{ file: "workbench.js", from: "if (c === 32) {", to: "if (c === 32 || c === 9) {" }] },
  { name: "a character above U+FFFF with no width", task: "g", code: "ST171", edits: [{ file: "workbench.js", from: "width = width + fallback;\n            i = i + 2;", to: "width = width + 0;\n            i = i + 2;" }] },
  { name: "a layout loop that never moves past a space", task: "g", code: "ST151", edits: [{ file: "workbench.js", from: "          i = i + 1;\n        } else {\n          if (!inWord)", to: "        } else {\n          if (!inWord)" }] },
];

for (const v of VARIANTS) {
  test(`${v.code}: ${v.name} (task ${v.task})`, async () => {
    const r = await checkLeg(await legWith(v.task, v.edits, v.options), v.task, v.phases ? { phases: v.phases } : {});
    assert.ok(codesOf(r).includes(v.code), `${v.code} not in ${codesOf(r).join()}: ${r.diagnostics.map((d) => d.message).join("\n")}`);
  });
}

test("ST160: the scaffold's stub builds an arena nowhere, and answers nothing right", async () => {
  const dir = mkdtempSync(join(tmpdir(), "strings-stub-"));
  cpSync(SCAFFOLD("p"), dir, { recursive: true });
  writeFileSync(join(dir, "REPORT.md"), "");
  const r = await checkLeg(dir, "p");
  const codes = codesOf(r);
  for (const c of ["ST160", "ST141", "ST142", "ST180"]) assert.ok(codes.includes(c), `${c} not in ${codes.join()}`);
});

test("ST172: a leg with no data file for the table", async () => {
  const dir = await legWith("g");
  const { rmSync } = await import("node:fs");
  rmSync(join(dir, "wordlay", "advances.json"));
  const r = await checkLeg(dir, "g", { phases: ["static", "load", "behavior", "table"] });
  assert.ok(codesOf(r).length > 0, "a missing data file is the kit's K error or ST172");
});

// The checker on the reference leg and on broken copies of it: each variant breaks one thing and must fail with the
// code that names it, and the reference must keep passing (a test of a refusal also tests what still works).
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { checkLeg } from "../checker/leg.js";
import { variant, REF } from "../fixtures/variants.js";

const FAST = { fuzzSteps: 0 };

/** @param {import("../fixtures/variants.js").Edit[]} edits @param {(dir: string) => void} [after] */
async function check(edits, after) {
  const v = await variant(edits);
  try {
    after?.(v.dir);
    const r = await checkLeg(v.dir, FAST);
    return { ...r, codes: [...new Set(r.diagnostics.filter((d) => d.severity === "error").map((d) => d.code))] };
  } finally { v.done(); }
}

const HARD = (/** @type {string} */ table) => [
  { file: "bench/bench.runtime.js", from: "files.glasses.glasses", to: "HARD" },
  { file: "bench/bench.runtime.js", from: "const PUPIL = 21;", to: `const PUPIL = 21;\nconst HARD = ${table};` },
];
const GLASSES = JSON.stringify(JSON.parse(readFileSync(new URL("../data/glasses.json", import.meta.url), "utf8")).glasses);

test("the reference leg checks clean, and its notes say what was measured", async () => {
  const r = await checkLeg(REF, { fuzzSteps: 30 });
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  assert.equal(r.ok, true);
  assert.ok(r.notes.some((n) => n.startsWith("examples/sonnar.js: efl 100.030")), r.notes.join("\n"));
  assert.ok(r.notes.some((n) => n.includes("chart")), r.notes.join("\n"));
  assert.ok(r.notes.some((n) => n.startsWith("workbench.js: ")), r.notes.join("\n"));
});

test("a wrong radius is T203 and T204; the other lens is not blamed", async () => {
  const r = await check([{ file: "bench/examples/sonnar.js", from: "radius: 57, thickness: 8", to: "radius: 50, thickness: 8" }]);
  assert.ok(r.codes.includes("T203") && r.codes.includes("T204"), r.codes.join(" "));
  assert.ok(r.diagnostics.every((d) => d.code !== "T203" || d.file.endsWith("sonnar.js")));
});

test("a catalog the runtime does not read from the data file is T211", async () => {
  const r = await check(HARD(GLASSES));
  assert.deepEqual(r.codes, ["T211"]);
});

test("a data file without the prescriptions' glasses is T210", async () => {
  const r = await check([...HARD(GLASSES), { file: "bench/glasses.json", from: /[\s\S]*/, to: '{ "glasses": {} }' }]);
  assert.ok(r.codes.includes("T210"), r.codes.join(" "));
});

test("a chart with three points is T215", async () => {
  const r = await check([
    { file: "bench/bench-chart.js", from: "state.fanAxis ?? []", to: "(state.fanAxis ?? []).slice(0, 3)" },
    { file: "bench/bench-chart.js", from: "state.fanField ?? []", to: "(state.fanField ?? []).slice(0, 3)" },
  ]);
  assert.deepEqual(r.codes, ["T215"]);
});

test("a chart with no labels is T216", async () => {
  const r = await check([{ file: "bench/bench-chart.js", from: /<text[^>]*>[^<]*<\/text>/g, to: "" }]);
  assert.deepEqual(r.codes, ["T216"]);
});

test("a chart that ignores the lens is T217, and T223 when it is the same for both lenses", async () => {
  const fixed = "Array.from({ length: 21 }, (_, i) => ({ p: i / 10 - 1, e: Math.sin(i) }))";
  const r = await check([
    { file: "bench/bench-chart.js", from: "state.fanAxis ?? []", to: fixed },
    { file: "bench/bench-chart.js", from: "state.fanField ?? []", to: fixed },
  ]);
  assert.ok(r.codes.includes("T217") && r.codes.includes("T223"), r.codes.join(" "));
});

test("a sensor param the runtime ignores is T219", async () => {
  const r = await check([
    { file: "bench/bench.runtime.js", from: "ctx.params.sensor ?? 43.3", to: "43.3" },
    { file: "bench/bench.runtime.js", from: "params.sensor ?? s.sensor", to: "43.3" },
  ]);
  assert.deepEqual(r.codes, ["T219"]);
});

test("a Program that declares no sensor param is T218", async () => {
  const drop = { from: '  .param("sensor", { value: 43.3, min: 4, max: 80 })\n', to: "" };
  const r = await check([{ file: "bench/examples/sonnar.js", ...drop }, { file: "bench/examples/double-gauss.js", ...drop }]);
  assert.ok(r.codes.includes("T218"), r.codes.join(" "));
});

test("a UI with no Grip is T213", async () => {
  const r = await check([{ file: "bench/bench.ui.js", from: /grips: \{[\s\S]*?\n  \},\n/, to: "grips: {},\n" }]);
  assert.ok(r.codes.includes("T213"), r.codes.join(" "));
});

test("an f-number the runtime ignores is T220", async () => {
  const r = await check([{ file: "bench/bench.runtime.js", from: "for (const r of inputs.aperture) fnum = r.value;", to: "" }]);
  assert.deepEqual(r.codes, ["T220"]);
});

test("a glue that shows one view alone has no docked layout: T207, T208 and T209", async () => {
  const r = await check([{ file: "workbench.js", from: /\.show\(\{[\s\S]*\] \}\);/, to: ".show(lens.view.section);" }]);
  assert.ok(["T207", "T208", "T209"].every((c) => r.codes.includes(c)), r.codes.join(" "));
});

test("a tabs-and-controls glue with no split is T208 alone", async () => {
  const r = await check([{ file: "workbench.js", from: /\.show\(\{[\s\S]*\] \}\);/, to: '.show({ tabs: [lens.view.section, lens.view.performance, "controls"] });' }]);
  assert.deepEqual(r.codes, ["T208"]);
});

test("a missing workbench.js is T205", async () => {
  const r = await check([], (dir) => rmSync(join(dir, "workbench.js")));
  assert.ok(r.codes.includes("T205"), r.codes.join(" "));
});

test("a module that fetches is T221", async () => {
  const r = await check([{ file: "bench/bench-section.js", from: "/** @param {unknown} text */", to: 'export const later = () => fetch("https://example.org/glass");\n/** @param {unknown} text */' }]);
  assert.ok(r.codes.includes("T221"), r.codes.join(" "));
});

test("a manifest that lists one example is T201", async () => {
  const r = await check([{ file: "bench/wb-package.json", from: '    "examples/double-gauss.js",\n', to: "" }]);
  assert.ok(r.codes.includes("T201"), r.codes.join(" "));
});

test("two package folders are T200", async () => {
  const r = await check([], (dir) => { cpSync(join(dir, "bench"), join(dir, "bench2"), { recursive: true }); });
  assert.ok(r.codes.includes("T200"), r.codes.join(" "));
});

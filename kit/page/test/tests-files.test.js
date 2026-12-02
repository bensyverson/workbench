// @ts-nocheck: the fixture Grammar is built at run time, so its builder chains are untyped.
// Leaf I60Amu: a manifest test runs with its package's data files, as the page and `wb run` give a run
// (`ctx.files`, kit/run/test/files.test.js), including in the replay from its own record.
import { test } from "node:test";
import assert from "node:assert/strict";
import { list } from "../../define/index.js";
import { tiny } from "../../run/test/helpers.js";
import { runTests } from "../index.js";

const GLASSES = [{ name: "BK7", nd: 1.5168 }, { name: "F2", nd: 1.62 }];
const bench = () => tiny("lens", { state: { glasses: list("str", 8), nd: "f64", note: list("str", 8) }, inputs: false, ports: {} }, {
  clock: () => ({ tick: 1 / 4 }),
  init: (_r, ctx) => ({ glasses: ctx.files.glasses.map((g) => g.name), nd: 0, note: [ctx.files.notes.trim()] }),
  step: (s, ctx) => ({ ...s, nd: ctx.files.glasses[1].nd }),
});

test("a manifest test sees the package's json and text data files as ctx.files", async () => {
  const W = bench();
  const data = {
    "data/glasses.json": { path: "data/glasses.json", kind: "json", from: "files.glasses", text: JSON.stringify(GLASSES), value: GLASSES },
    "data/notes.txt": { path: "data/notes.txt", kind: "text", from: "files.notes", text: "  hello\n" },
  };
  const loaded = { name: "lens", content: "c1", dialect: W.grammar.dialect, grammar: W.grammar, ui: null, runtime: W.runtime, examples: ["examples/01.js"], refusals: [], foreign: [], data, diagnostics: [],
    tests: [{ name: "reads-files", example: "examples/01.js", inputs: [], until: 1, expect: [{ at: 1, state: { glasses: ["BK7", "F2"], nd: 1.62, note: ["hello"] } }] }] };
  const modules = { "examples/01.js": { default: () => W.grammar("b") } };
  const r = await runTests(loaded, { importModule: async (p) => modules[p] });
  assert.deepEqual(r.diagnostics, []);
  assert.equal(r.results[0].ok, true);
});

// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The generated fuzzer's long run (leaf X7ckxu): many seeds and long sequences over the render fixture (examples/render)
// as a glue and as a preset. The short seeded run is in test/view-fuzz.test.js; this one is where a rare interleaving
// (a drag across a rebuild, a preview after a refused commit) has room to show.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset } from "../../../core/load.js";
import { loadRenders } from "../view-check.js";
import { fuzzWorkbench, formatFailure } from "../view-fuzz.js";
import { RENDER_FIXTURE } from "../fixtures/render-fixture.js";
import { renderDiagnostics } from "../view-check.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../${RENDER_FIXTURE.dir}/${p}`, import.meta.url));
const PACKAGES = Object.fromEntries(RENDER_FIXTURE.packages.map((n) => [n, readPackageDir(dir(n))]));

const SEEDS = 40, STEPS = 400;

test(`the glue: ${SEEDS} seeds of ${STEPS} interactions each find nothing`, async () => {
  const loaded = await loadWorkbench({ packages: PACKAGES, glue: { path: RENDER_FIXTURE.glue, text: readFileSync(dir(RENDER_FIXTURE.glue), "utf8") } }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const { renders } = await loadRenders(loaded, env.importUrl);
  for (let seed = 1; seed <= SEEDS; seed++) {
    const r = fuzzWorkbench(loaded, { seed, steps: STEPS, renders });
    assert.equal(r.failure, null, formatFailure(r));
  }
});

test(`a preset: ${SEEDS} seeds of ${STEPS} interactions each find nothing`, async () => {
  const loaded = await loadPreset({ packages: { pins: PACKAGES.pins }, package: "pins", example: "examples/three.js" }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const { renders } = await loadRenders(loaded, env.importUrl);
  for (let seed = 1; seed <= SEEDS; seed++) {
    const r = fuzzWorkbench(loaded, { seed, steps: STEPS, renders });
    assert.equal(r.failure, null, formatFailure(r));
  }
});

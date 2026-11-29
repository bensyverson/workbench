// @ts-nocheck: loaded workbenches are generated, which TypeScript cannot follow here.
// Times the load-time render check (kit/page/host/view-check.js's renderDiagnostics) on a preset whose render view
// binds an input to a param, once with a param only run-time code reads and once with one build-time code reads: the
// judge asks the run what each value the input can send would be refused for (kit/run's run.refusal), and for a
// build-time param the run answers by calling the host's build. Usage: README.md.

import { fileURLToPath } from "node:url";
import { readPackageDir } from "../pkg/dir.js";
import { readFileSync } from "node:fs";
import { loadPreset, loadWorkbench, reloadText } from "../../kit/page/host/load.js";
import { renderDiagnostics } from "../../kit/page/host/view-check.js";
import { hashText, MANIFEST_PATH } from "../../kit/package/index.js";
import { ENV } from "../lens-trial/checker/env.js";

const DIR = fileURLToPath(new URL("../draw-trial/massaged/2026-11-26-compose/particles", import.meta.url));
const flag = (/** @type {string} */ name, /** @type {number} */ fallback) => { const i = process.argv.indexOf(`--${name}`); return i < 0 ? fallback : Number(process.argv[i + 1]); };
const N = flag("n", 200), WARM = flag("warm", 50);

/** The inputs a panel can hold, each bound to `param`: what the check judges differs by the input's type. */
const INPUTS = {
  range: (param) => `<input type="range" min="1" max="400" step="1" wb-param="${param}" value="\${snapshot.params.${param}}"/>`,
  number: (param) => `<input type="number" min="1" max="400" step="1" wb-param="${param}" value="\${snapshot.params.${param}}"/>`,
  button: (param) => `<button type="button" wb-param="${param}" wb-value="100">set</button>`,
};

/** The particles package with a build-time param `cap` (the most particles alive) and a render view holding `markup`. */
async function packageWith(markup) {
  const files = { ...readPackageDir(DIR) };
  const set = async (path, text) => { files[path] = text; const m = JSON.parse(String(files[MANIFEST_PATH])); m.files[path] = await hashText(text); if (path.endsWith("-panel.js") && !m.modules.includes(path)) m.modules.push(path); files[MANIFEST_PATH] = `${JSON.stringify(m, null, 2)}\n`; };
  const change = async (path, from, to) => { const was = String(files[path]); if (!was.includes(from)) throw new Error(`${path} has no ${from}`); await set(path, was.replace(from, to)); };
  await change("examples/01.js", `.param("wind", { value: 0, min: -100, max: 100 })`, `.param("wind", { value: 0, min: -100, max: 100 })\n  .param("cap", { value: 200, min: 1, max: 400 })`);
  await change("examples/01.js", ".maxParticles(500)", ".maxParticles($.cap)");
  await change("particles.ui.js", "  tiles: {", `  views: { panel: { render: "./particles-panel.js", label: "Panel" } },\n  tiles: {`);
  await set("particles-panel.js", `export function render(snapshot) { return \`<form>${markup}</form>\`; }\n`);
  return files;
}

const quantile = (xs, q) => xs[Math.min(xs.length - 1, Math.floor(q * xs.length))];
const summary = (ms) => { const xs = [...ms].sort((a, b) => a - b); return { median: quantile(xs, 0.5), p95: quantile(xs, 0.95) }; };

const rows = [];
for (const [kind, input] of Object.entries(INPUTS)) {
  /** @type {Record<string, { loaded: any, builds: number, times: number[], found: number }>} */
  const arms = {};
  for (const [arm, param] of [["run-time", "rate"], ["build-time", "cap"]]) {
    const loaded = await loadPreset({ packages: { particles: await packageWith(input(param)) }, package: "particles", example: "examples/01.js" }, ENV);
    const errors = loaded.diagnostics.filter((d) => d.severity === "error" && !/^W/.test(d.code));
    if (errors.length) throw new Error(`${kind}, ${arm}: the preset did not load clean: ${errors.map((d) => `${d.code} ${d.message}`).join("; ")}`);
    const build = loaded.rebuild;
    const a = { loaded, builds: 0, times: [], found: 0 };
    loaded.rebuild = (...args) => { a.builds++; return build(...args); };
    arms[arm] = a;
  }
  // in turn, so whatever else the machine is doing falls on both alike
  for (let i = 0; i < WARM + N; i++) {
    for (const a of Object.values(arms)) {
      a.builds = 0;
      const t0 = performance.now();
      a.found = (await renderDiagnostics(a.loaded, ENV.importUrl)).length;
      if (i >= WARM) a.times.push(performance.now() - t0);
    }
  }
  const run = summary(arms["run-time"].times), built = summary(arms["build-time"].times);
  rows.push({ input: kind, "run-time ms": run.median.toFixed(3), "build-time ms": built.median.toFixed(3), "adds ms": (built.median - run.median).toFixed(3), "builds per check": arms["build-time"].builds, "ms per build": arms["build-time"].builds ? ((built.median - run.median) / arms["build-time"].builds).toFixed(4) : "-", "p95 ms (run, build)": `${run.p95.toFixed(2)}, ${built.p95.toFixed(2)}`, W: `${arms["run-time"].found}, ${arms["build-time"].found}` });
}

// What the check adds to a text built again (reloadText runs it since issue 04M7fS: an Apply, a write-back, an undo),
// on the render fixture (examples/render: two parts, three render views): the whole reload, and the check alone on
// its result, in turn.
const FIXTURE = fileURLToPath(new URL("../../examples/render", import.meta.url));
const glue = readFileSync(`${FIXTURE}/workbench.js`, "utf8");
const fixture = await loadWorkbench({ packages: { pins: readPackageDir(`${FIXTURE}/pins`), tag: readPackageDir(`${FIXTURE}/tag`) }, glue: { path: "workbench.js", text: glue } }, ENV);
const whole = [], check = [];
for (let i = 0; i < WARM + N; i++) {
  // a write-back's edit: one pin moved, a different text each time
  const text = glue.replace(".pin({ at: [40, 30] })", `.pin({ at: [${40 + (i % 50)}, 30] })`);
  const t0 = performance.now();
  const next = await reloadText(fixture, text, ENV);
  const t1 = performance.now();
  await renderDiagnostics(next, ENV.importUrl);
  const t2 = performance.now();
  if (i >= WARM) { whole.push(t1 - t0); check.push(t2 - t1); }
}
const reload = { "reloadText ms": summary(whole).median.toFixed(3), "of which the render check ms": summary(check).median.toFixed(3), "p95 ms (reload, check)": `${summary(whole).p95.toFixed(2)}, ${summary(check).p95.toFixed(2)}` };
if (process.argv.includes("--json")) console.log(JSON.stringify({ rows, reload }, null, 2)); else { console.table(rows); console.table([reload]); }

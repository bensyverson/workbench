// A whole check of a target: what loading it says (its packages, the composition, the render check), each package's
// examples, refusals and tests, then a play of the target and of every example, since a fault can show only in a run.
// A tool has no run: its previews are checked by the load of a composed target, and here where nothing composed.

import { loadPreset, runLoadedTests } from "../core/load.js";
import { checkExamples, rewriteSpecifiers, textOf } from "../package/index.js";
import { withScope, moduleScope } from "../define/index.js";
import { toolDiagnostics } from "../page/host/panel-check.js";
import { open } from "./open.js";
import { openPackage } from "./target.js";
import { play, heardOutside } from "./play.js";
import { loadDiagnostic, diagnostic } from "./diagnostic.js";

/** @typedef {import("./diagnostic.js").Diagnostic & { of?: string }} Found  `of`: the example whose play said it */
/**
 * `tests.passed` is null when the tests were not run. `tool`: given for a package that is a tool, which has none of
 * the rest.
 * @typedef {{ name: string, runtime: boolean, examples: number, refusals: number, tests: { declared: number, passed: number | null }, tool?: { views: number } }} PackageSummary
 */
/** @typedef {{ of: string, played: import("./play.js").Report["played"], unrunnable?: string[], parts: import("./play.js").PartState[], views: import("./views.js").ViewState[] }} Played */
/**
 * `cut`: the wall guard fired, so not everything was run.
 * @typedef {{ target: string, packages: PackageSummary[], plays: Played[], diagnostics: Found[], cut: boolean }} CheckReport
 */
/** @typedef {Pick<import("./play.js").PlayOptions, "seconds" | "seed" | "expired" | "uncaught">} CheckOptions */

/**
 * The package's examples and refusals. A refusal's module is given its scope as an example's is.
 * @param {any} pkg  the loader's HostPackage @param {string} root @param {import("../core/load.js").LoadEnv} env
 */
async function examplesOf(pkg, root, env) {
  const refusals = new Set((pkg.loaded.refusals ?? []).map((/** @type {any} */ r) => r.module));
  const urls = new Map(pkg.urls);
  if (refusals.size) {
    for (const m of rewriteSpecifiers(pkg.files, (p) => /** @type {string} */ (pkg.urls.get(p)), env.urls.define).modules) if (refusals.has(m.path)) urls.set(m.path, env.makeUrl(withScope(m.text)));
  }
  const found = await checkExamples(pkg.loaded, {
    importModule: (path) => env.importUrl(/** @type {string} */ (urls.get(path))),
    buildOptions: (path, mod) => moduleScope(textOf(pkg.files[path]) ?? "", mod),
  });
  return {
    refused: new Set(found.map((d) => d.file)),
    diagnostics: found.map((d) => diagnostic({ code: d.code, severity: "error", source: `package ${pkg.label}`, message: d.message, fix: d.fix, file: `${root}/${d.file}`, line: d.line })),
  };
}

/** A test's diagnostic, placed in the manifest that holds the test, with a remedy. @param {any} d @param {string} label @param {string} root */
const testDiagnostic = (d, label, root) => diagnostic({
  code: d.code, severity: "error", source: `package ${label}`, file: `${root}/${d.file ?? "wb-package.json"}`,
  message: d.message,
  fix: d.fix ?? `make the package do what test "${d.test}" expects, or correct the expectation in ${root}/wb-package.json`,
});

/**
 * @param {import("./open.js").Source | import("./target.js").PackageSource} source
 * @param {CheckOptions} options @param {import("../core/load.js").LoadEnv} env
 * @returns {Promise<CheckReport>}
 */
export async function check(source, options, env) {
  const expired = options.expired ?? (() => false);
  const glue = "glue" in source;
  const opened = glue ? await open(source, env) : await openPackage(source, env);
  const only = glue ? undefined : /** @type {Awaited<ReturnType<typeof openPackage>>} */ (opened).example;
  const { target, roots, loaded } = opened;
  /** @type {CheckReport} */
  const report = { target, packages: [], plays: [], diagnostics: [], cut: false };
  const seen = new Set();
  /** Each row once, however many of the loads and plays say it. @param {import("./diagnostic.js").Diagnostic[]} list @param {string} [of] */
  const say = (list, of) => {
    for (const d of list) {
      if (seen.has(d.text)) continue;
      seen.add(d.text);
      if (of === undefined) { report.diagnostics.push(d); continue; }
      const [first, ...rest] = d.text.split("\n");
      report.diagnostics.push({ ...d, of, text: [`${first} [playing ${of}]`, ...rest].join("\n") });
    }
  };
  /** @param {string} of @param {Parameters<typeof play>[0]} what @param {string} [example] */
  const played = async (of, what, example) => {
    const r = await play(what, { seconds: options.seconds, seed: options.seed, expired, uncaught: options.uncaught }, env);
    say(r.diagnostics, example);
    report.plays.push({ of, played: r.played, ...(r.unrunnable ? { unrunnable: r.unrunnable } : {}), parts: r.parts, views: r.views });
    if (r.played?.cut === "wall_guard") report.cut = true;
  };

  say(loaded.diagnostics.map((d) => loadDiagnostic(d, roots, loaded)));
  if (!loaded.composed) {
    say((await toolDiagnostics(loaded, env.importUrl)).map((d) => diagnostic({ code: d.code, severity: d.severity, source: `package ${d.view.pkg.label}`, view: d.view.key, file: `${roots[d.view.pkg.label] ?? d.view.pkg.label}/${d.view.module.replace(/^\.\//, "")}`, message: d.message, fix: d.fix })));
  }
  /** @type {Map<string, Set<string | undefined>>} */
  const refused = new Map();
  for (const pkg of loaded.packages) {
    const root = roots[pkg.label] ?? pkg.label;
    const examples = await examplesOf(pkg, root, env);
    refused.set(pkg.label, examples.refused);
    say(examples.diagnostics);
    const tests = pkg.loaded.tests ?? [];
    /** @type {PackageSummary} */
    const summary = { name: pkg.name, runtime: Boolean(pkg.loaded.runtime), examples: pkg.loaded.examples.length, refusals: pkg.loaded.refusals.length, tests: { declared: tests.length, passed: tests.length ? null : 0 }, ...(pkg.loaded.tool ? { tool: { views: Object.keys(pkg.loaded.tool.views).length } } : {}) };
    report.packages.push(summary);
    // a test builds an example, so a package whose examples fail would only be told the same again
    if (!tests.length || pkg.loaded.examples.some((/** @type {string} */ e) => examples.refused.has(e))) continue;
    if (expired()) { report.cut = true; continue; }
    const [ran] = await runLoadedTests({ ...loaded, packages: [pkg] }, env);
    // no result at all: the tests were refused as declared, and none ran
    if (ran.results.length) summary.tests.passed = ran.results.filter((r) => r.ok).length;
    say(ran.diagnostics.map((d) => testDiagnostic(d, pkg.label, root)));
  }

  if (glue) {
    if (expired()) report.cut = true;
    else await played(target, { target, roots, loaded });
  }
  for (const pkg of loaded.packages) {
    if (!pkg.loaded.runtime) continue;
    const root = roots[pkg.label] ?? pkg.label;
    for (const example of pkg.loaded.examples) {
      if (only !== undefined && example !== only) continue;
      const of = `${root}/${example}`;
      if (refused.get(pkg.label)?.has(example)) { report.plays.push({ of, played: null, parts: [], views: [] }); continue; }
      if (expired()) { report.cut = true; continue; }
      const preset = await loadPreset({ packages: { [pkg.label]: pkg.files }, package: pkg.name, example }, env);
      await played(of, { target: of, roots, loaded: preset }, of);
    }
  }
  // a package that did not load has no examples to name, and the one asked for was not played
  if (only !== undefined && !loaded.packages.length) report.plays.push({ of: target, played: null, parts: [], views: [] });
  // what loading threw is otherwise heard only by a play, and there may have been none
  say(await heardOutside(options.uncaught));
  return report;
}

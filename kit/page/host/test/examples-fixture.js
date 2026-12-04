// @ts-nocheck: a fixture for the host's tests (it holds no test of its own; it lives here because it reads folders,
// and code under kit/ outside a test/ folder imports no Node built-in).
// The living examples the host's tests load, read from disk the way the page reads a fetch: the survey (examples/survey:
// three packages whose views are one stack, driven with keys) and the lens bench (examples/lens: one package, shown
// alone). Neither is a founding example. A test that needs a faulty package plants the fault (fixtures/render-fixture.js).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset } from "../../../core/load.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { renderDiagnostics } from "../view-check.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
/** How a Node test loads what the page loads: modules from data: URLs (the page uses blob: URLs). */
export const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
/** `env` with a new URL for every module made, as a blob URL is: in Node, data: URLs of equal text name one module. */
export function blobEnv() {
  let made = 0;
  return { ...env, makeUrl: (text) => env.makeUrl(`${text}\n//${++made}`) };
}
/** The repository's root, with a trailing slash. */
export const ROOT = fileURLToPath(new URL("../../../../", import.meta.url));

/** The survey's folder from the repo root, its packages in the glue's import order, and its glue. */
export const SURVEY = Object.freeze({ dir: "examples/survey", packages: Object.freeze(["site", "rover", "tally", "diagnostics"]), glue: "workbench.js" });
/** The survey's glue text. */
export const surveyGlue = () => readFileSync(`${ROOT}${SURVEY.dir}/${SURVEY.glue}`, "utf8");
/** The survey's packages (these, or all of them), each a { path: text | bytes } map. @param {string[]} [names] */
export const surveyPackages = (names = SURVEY.packages) => Object.fromEntries(names.map((n) => [n, readPackageDir(`${ROOT}${SURVEY.dir}/${n}`)]));
/** The lens bench's package. */
export const lensPackage = () => readPackageDir(`${ROOT}examples/lens`);

/** The loaded workbench's error diagnostics, as text. @param {{ diagnostics: any[] }} w */
export const errors = (w) => w.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);

/** The survey as the page loads it, clean. @param {{ glue?: string }} [o] */
export async function survey(o = {}) {
  const w = await loadWorkbench({ packages: surveyPackages(), glue: { path: SURVEY.glue, text: o.glue ?? surveyGlue() } }, env);
  assert.deepEqual(errors(w), []);
  return w;
}

/** One of a survey package's examples, or the lens bench's, as a one-part preset. @param {string} name @param {string} example @param {object} [more] */
export async function preset(name, example, more = {}) {
  const packages = { [name]: name === "lens" ? lensPackage() : surveyPackages([name])[name] };
  return loadPreset({ packages, package: name, example, ...more }, env);
}

/** A session on a loaded workbench with no page behind it: frames ticked by hand. */
export function mount(w, options = {}) {
  const f = frames();
  const seen = [], commits = [], staged = [];
  const s = createSession(w, { requestFrame: f.requestFrame, onFrame: (snap) => seen.push(snap), onCommit: (c) => commits.push(c), onStage: (ds) => staged.push(...ds), ...options });
  return { s, f, seen, commits, staged };
}
/** Frames every 16 ms from `from` up to `to` milliseconds. */
export const play = (f, to, from = 0) => { for (let ms = from; ms <= to; ms += 16) f.tick(ms); };

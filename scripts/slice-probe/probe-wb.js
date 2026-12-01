// Do kit/wb's open, play, check and show run in the page on examples/survey, and how long does each take? Published at
// the root of the folder, beside kit/ and examples/; what it uses of the page and the kit is handed to it.

import { clip, failure } from "./probe-code.js";

const SURVEY = "examples/survey/workbench.js";
const SURVEY_ROOT = "examples/survey";
/** An Event output that drops, a value output and a value that crosses a wire. */
const TAPS = ["ground.out.taken", "ground.out.left", "scout.out.at"];
/** kit/wb's plays are synchronous: past this, a call cuts itself short. */
const GUARD_MS = 60_000;

/**
 * The loader env kit/page/host/main.js makes for itself, which it does not export.
 * @param {{ base: string, importModule: (url: string) => Promise<any>, renderCheck: any, makeUrl?: (text: string) => string }} page
 *   `base`: a URL in the folder that holds kit/
 * @returns {any}
 */
export function pageEnv({ base, importModule, renderCheck, makeUrl }) {
  return {
    urls: { define: new URL("kit/define/index.js", base).href, workbench: new URL("kit/workbench/index.js", base).href },
    makeUrl: makeUrl ?? ((/** @type {string} */ text) => URL.createObjectURL(new Blob([text], { type: "text/javascript" }))),
    importUrl: importModule,
    renderCheck,
  };
}

/** Survey's workbench file and the packages it imports, fetched as the page fetches them. @param {any} sources  kit/core/sources.js @param {string} base @param {(url: string) => Promise<Response>} fetchFn */
async function survey(sources, base, fetchFn) {
  const url = new URL(SURVEY, base).href;
  const { glue, diagnostics } = await sources.fetchGlue(url, fetchFn);
  if (!glue) throw new Error(diagnostics.map((/** @type {any} */ d) => d.message).join("; "));
  /** @type {Record<string, any>} */
  const packages = {};
  /** @type {Record<string, string>} */
  const roots = {};
  const problems = [...diagnostics];
  for (const name of sources.importedPackages(glue.text)) {
    const got = await sources.fetchPackage(new URL(`${name}/`, url).href, fetchFn);
    packages[name] = got.files;
    roots[name] = `${SURVEY_ROOT}/${name}`;
    problems.push(...got.diagnostics);
  }
  return { source: { glue, packages, roots }, problems };
}

const rows = (/** @type {{ text?: string, message?: string }[]} */ list) => list.slice(0, 10).map((d) => clip(d.text ?? d.message, 300));

/**
 * Runs each call on survey and puts what came of it in `out`, a step at a time.
 * @param {object} env
 * @param {() => Promise<{ wb: any, sources: any, renderDiagnostics: any }>} env.loadKit
 * @param {(url: string) => Promise<any>} env.importModule
 * @param {(url: string) => Promise<Response>} env.fetchFn
 * @param {() => number} env.now
 * @param {(ms: number) => Promise<unknown>} env.sleep
 * @param {(text: string) => string} [env.makeUrl]  for a test: Node cannot import a blob: URL
 * @param {string} [env.base]
 * @param {Record<string, any>} out
 * @param {() => Promise<unknown>} [told]  after each step
 */
export async function runWb({ loadKit, importModule, fetchFn, now, sleep, makeUrl, base = new URL("./", import.meta.url).href }, out, told = async () => {}) {
  /**
   * @param {string} name @param {() => Promise<any>} call @param {(value: any) => object} tell
   * @returns {Promise<any>} what the call gave, or null when it threw
   */
  const step = async (name, call, tell) => {
    // a turn first, so the page shows the step before: the call may not yield
    await sleep(0);
    const before = now();
    const ms = () => Math.round(now() - before);
    let value = null;
    try {
      value = await call();
      const took = ms();
      out[name] = { ok: true, ms: took, ...tell(value) };
    } catch (e) {
      value = null;
      out[name] = { ok: false, ms: ms(), error: failure(e) };
    }
    await told();
    return value;
  };
  const guard = () => { const deadline = now() + GUARD_MS; return () => now() > deadline; };

  const had = await step("files", async () => {
    const kit = await loadKit();
    const got = await survey(kit.sources, base, fetchFn);
    return { kit, ...got };
  }, ({ source, problems }) => ({ packages: Object.keys(source.packages), problems: rows(problems) }));
  if (!had) return;
  const { kit: { wb, renderDiagnostics }, source } = had;
  const env = pageEnv({ base, importModule, renderCheck: renderDiagnostics, makeUrl });

  const opened = await step("open", () => wb.open(source, env), ({ loaded }) => ({ built: Boolean(loaded.composed), diagnostics: loaded.diagnostics.map((/** @type {any} */ d) => clip(`${d.code} ${d.message}`, 300)).slice(0, 10) }));
  if (opened) {
    await step("play", () => wb.play(opened, { state: true, taps: TAPS, expired: guard() }, env), (report) => ({
      exit: wb.exitOf(report),
      played: report.played,
      parts: report.parts,
      views: report.views.length,
      diagnostics: rows(report.diagnostics),
      state: (report.read?.state ?? []).map((/** @type {any} */ s) => ({ part: s.part, chars: s.state === null ? 0 : JSON.stringify(s.state).length })),
      taps: (report.read?.taps ?? []).map((/** @type {any} */ t) => (t.kind === "event" ? { address: t.address, records: t.records.length } : { address: t.address, value: t.value })),
    }));
  }
  await step("check", () => wb.check(source, { expired: guard() }, env), (report) => ({
    exit: wb.checkExit(report),
    packages: report.packages,
    plays: report.plays.length,
    cut: report.cut,
    diagnostics: rows(report.diagnostics),
  }));
  await step("show", () => wb.show(source, env), (shown) => ({
    built: shown.built,
    parts: shown.parts.map((/** @type {any} */ p) => p.name),
    wires: shown.wires.length,
    diagnostics: rows(shown.diagnostics),
  }));
}

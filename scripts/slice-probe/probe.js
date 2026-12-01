// The entry page's reporter, published beside it. It starts the kit page, reads what the page then shows, tries what
// probe-code.js and probe-wb.js try, and writes that to the artifact's database when there is one. It imports nothing
// of the kit: what it uses of the page is handed to it.
//
// The kit page's start() returns nothing, so the run and its diagnostics are read from the DOM it draws (`#status`
// and `#diag`).

import { askClaude, tryEval, clip, failure } from "./probe-code.js";
import { runWb } from "./probe-wb.js";

export const RESULT_DOC = "probe/code-results";
const LOAD_TIMEOUT_MS = 60_000;
/** Views draw, and say what is wrong with them, after the status line says the run is there. */
const SETTLE_MS = 3000;
const POLL_MS = 100;

/** What the kit page's status line says of the run. @param {string} text @returns {"running" | "failed" | "pending"} */
export function runStatus(text) {
  if (/^(T |after )/.test(text)) return "running";
  if (/^(did not build|built, not run|load a workbench)/.test(text)) return "failed";
  return "pending";
}

/** The answers in a line, for the panel. @param {Record<string, any>} result */
export function summary(result) {
  const parts = [`run ${result.run}`];
  const e = result.evalAsync;
  if (e) parts.push(`async eval ${e.ok ? "ok" : e.error?.code ?? "wrong value"}`);
  for (const [name, s] of Object.entries(/** @type {Record<string, any>} */ (result.wb ?? {}))) parts.push(`wb ${name} ${s.ok ? `${Math.round(s.ms)} ms${s.exit ? ` (exit ${s.exit})` : ""}` : "failed"}`);
  return parts.join(", ");
}

/** @param {any} document */
export function readPage(document) {
  const statusText = document.getElementById("status")?.textContent ?? "";
  const diagnostics = [...document.querySelectorAll("#diag .diag")].map((d) => ({
    source: String(d.closest(".dgroup")?.querySelector("h4")?.firstChild?.textContent ?? ""),
    severity: d.classList.contains("error") ? "error" : "warning",
    text: clip(d.textContent),
  }));
  return { run: runStatus(statusText), statusText, diagnostics };
}

/**
 * Writes the result document, one write at a time; a refused write is told and does not stop the next.
 * @param {any} db @param {(why: string) => void} failed
 */
export function reporter(db, failed) {
  let last = Promise.resolve();
  return (/** @type {object} */ result) => {
    const data = JSON.parse(JSON.stringify(result));
    last = last.then(() => db.doc(RESULT_DOC).set(data)).catch((e) => { const f = failure(e); failed(`${f.code}: ${f.message}`); });
    return last;
  };
}

/**
 * Starts the kit page, then tries an async evaluation and kit/wb's calls, and keeps the result: on the page, and in the
 * database when this view has one, written as it goes so a step that stops the page leaves the earlier ones.
 * @param {object} env
 * @param {any} env.document
 * @param {any} env.claude  `window.claude`, or undefined
 * @param {string} env.userAgent
 * @param {string} env.search  the query handed to the kit page's start
 * @param {string[]} env.errors  uncaught errors, appended to as they come
 * @param {(update: () => void) => void} [env.onErrors]  told what to call when one comes
 * @param {() => Promise<(host: { importModule: (url: string) => Promise<any>, search: string }) => void>} env.loadStart
 * @param {Parameters<typeof runWb>[0]["loadKit"]} env.loadKit  kit/wb and what it needs of the page
 * @param {(url: string) => Promise<Response>} env.fetchFn
 * @param {(text: string) => string} [env.makeUrl]  see runWb
 * @param {import("./probe-code.js").MakeFunction} [env.makeFunction]  see tryEval
 * @param {(url: string) => Promise<any>} env.importModule
 * @param {() => number} env.now  milliseconds since the page began to load
 * @param {(ms: number) => Promise<unknown>} env.sleep
 * @param {() => boolean} env.styled  whether the stylesheet applied
 */
export async function runProbe(env) {
  const { document, claude } = env;
  const $ = (/** @type {string} */ id) => document.getElementById(id);
  /** @type {Record<string, any>} */
  const result = {
    at: new Date().toISOString(),
    userAgent: env.userAgent,
    search: env.search,
    db: claude ? "pending" : "no window.claude",
    run: "pending",
  };
  /** @type {((r: object) => Promise<void>) | null} */
  let write = null;
  const update = async () => {
    result.errors = env.errors.slice(0, 30).map((e) => clip(e));
    $("probe-out").textContent = JSON.stringify(result, null, 1);
    await write?.(result);
  };
  env.onErrors?.(() => { void update(); });

  // not awaited before the load: `use` may take seconds to answer that there is none
  const stored = (async () => {
    if (!claude) return;
    try {
      const db = await claude.use("db");
      result.db = db ? "present" : "absent";
      if (db) write = reporter(db, (why) => { result.dbError = why; $("probe-state").textContent = `the report was not saved: ${why}`; });
    } catch (e) { result.db = `use failed: ${failure(e).message}`; }
    await update();
  })();

  const ask = $("probe-ask");
  // enabled once the page's own steps are done: kit/wb's calls hold the thread
  ask.disabled = true;
  ask.onclick = async () => {
    ask.disabled = true;
    $("probe-state").textContent = "asking Claude…";
    try { result.sample = await askClaude(claude, { now: env.now, makeFunction: env.makeFunction }); } catch (e) { result.sample = { capability: "failed", error: failure(e) }; }
    $("probe-state").textContent = `asked: ${result.sample.error?.code ?? result.sample.capability}`;
    ask.disabled = false;
    await update();
  };

  try {
    const start = await env.loadStart();
    start({ importModule: env.importModule, search: env.search });
    const deadline = env.now() + LOAD_TIMEOUT_MS;
    while (readPage(document).run === "pending" && env.now() < deadline) await env.sleep(POLL_MS);
    result.loadMs = Math.round(env.now());
    await env.sleep(SETTLE_MS);
    const read = readPage(document);
    Object.assign(result, read, { run: read.run === "pending" ? "timed out" : read.run });
  } catch (e) {
    result.run = "not loaded";
    result.loadError = failure(e).message;
  }
  result.stylesheet = env.styled();
  const state = $("probe-state");
  const progress = () => { state.textContent = `trying: ${summary(result)}`; return update(); };
  await stored;
  await progress();
  result.evalAsync = await tryEval(env);
  await progress();
  result.wb = {};
  try { await runWb(env, result.wb, progress); } catch (e) { result.wbError = failure(e); }
  state.textContent = `done: ${summary(result)}${claude ? "" : " (not in an artifact: nothing is reported)"}`;
  state.dataset.done = "yes";
  ask.disabled = !claude;
  await update();
  return { result, update };
}

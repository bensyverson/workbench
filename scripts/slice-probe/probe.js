// The entry page's reporter, published beside it. It starts the kit page, reads what the page then shows, and writes
// that to the artifact's database when there is one. It imports nothing: what it uses of the page is handed to it.
//
// The kit page's start() returns nothing, so the run and its diagnostics are read from the DOM it draws (`#status`
// and `#diag`).

export const RESULT_DOC = "probe/results";
const LOAD_TIMEOUT_MS = 60_000;
/** Views draw, and say what is wrong with them, after the status line says the run is there. */
const SETTLE_MS = 3000;
const POLL_MS = 100;
const ADD_PROMPT = "Call the add tool with a = 4321 and b = 1234, then reply with only the number it returns.";

/** @param {unknown} text @param {number} [max] */
const clip = (text, max = 600) => { const s = String(text); return s.length > max ? `${s.slice(0, max)}…` : s; };

/** @param {any} e  an Error, or a capability's `{ code, message }` */
const failure = (e) => ({ code: String(e?.code ?? e?.name ?? "unknown"), message: clip(e?.message ?? e) });

/** What the kit page's status line says of the run. @param {string} text @returns {"running" | "failed" | "pending"} */
export function runStatus(text) {
  if (/^(T |after )/.test(text)) return "running";
  if (/^(did not build|built, not run|load a workbench)/.test(text)) return "failed";
  return "pending";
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
 * One `sample` call with one page tool, and what came of it.
 * @param {any} claude  `window.claude`, or undefined @param {() => number} [now]
 * @returns {Promise<Record<string, any>>}
 */
export async function askClaude(claude, now = Date.now) {
  if (!claude) return { capability: "no window.claude" };
  const sample = await claude.use("sample");
  if (!sample) return { capability: "absent" };
  /** @type {Record<string, any>} */
  const out = { capability: "present" };
  try { out.limits = await sample.limits(); } catch (e) { out.limitsError = failure(e); }
  /** @type {any[]} */
  const calls = [];
  const add = {
    name: "add",
    description: "Adds two numbers and returns the sum.",
    inputSchema: { type: "object", properties: { a: { type: "number" }, b: { type: "number" } }, required: ["a", "b"] },
    execute: (/** @type {any} */ input) => { calls.push(input); return Number(input.a) + Number(input.b); },
  };
  const before = now();
  try {
    const r = await sample(ADD_PROMPT, { modelTier: "quick", tools: [add] });
    Object.assign(out, { answer: clip(r.text), truncated: r.truncated, modelTierApplied: r.modelTierApplied });
  } catch (e) { out.error = failure(e); }
  return Object.assign(out, { toolRan: calls.length > 0, toolCalls: calls.slice(0, 5), ms: Math.round(now() - before) });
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
 * Starts the kit page and keeps the result: on the page, and in the database when this view has one.
 * @param {object} env
 * @param {any} env.document
 * @param {any} env.claude  `window.claude`, or undefined
 * @param {string} env.userAgent
 * @param {string} env.search  the query handed to the kit page's start
 * @param {string[]} env.errors  uncaught errors, appended to as they come
 * @param {(update: () => void) => void} [env.onErrors]  told what to call when one comes
 * @param {() => Promise<(host: { importModule: (url: string) => Promise<any>, search: string }) => void>} env.loadStart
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
  ask.disabled = !claude;
  ask.onclick = async () => {
    ask.disabled = true;
    $("probe-state").textContent = "asking Claude…";
    try { result.sample = await askClaude(claude, env.now); } catch (e) { result.sample = { capability: "failed", error: failure(e) }; }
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
  $("probe-state").textContent = `${result.run}${claude ? "" : " (not in an artifact: nothing is reported)"}`;
  await stored;
  await update();
  return { result, update };
}

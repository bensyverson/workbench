// What the boot test puts into a bundled page, and the page it makes. `instrument` adds two scripts to a `wb bundle` file: one at
// the head that watches every Worker the page starts (its URL scheme, whether it answered, whether it errored) and one after the
// page's own script that waits for the page to settle, reads what it shows, and writes it as JSON into `#result` with
// `data-done`, the driver's convention (../README.md). The page's own files are not touched. Both scripts are real functions,
// type-checked here and sent as their source text (`Function.prototype.toString`), so they use nothing outside themselves.

/**
 * @typedef {{ scheme: string, answered: boolean, errors: string[] }} WorkerSeen one `new Worker(...)` the page made
 * @typedef {{ name: string, found: boolean, tokens: import("./tokens.js").Token[] }} PaneRead a pane's tokens as the DOM shows them
 * @typedef {{
 *   ua: string,
 *   status: string,
 *   root: string,
 *   booted: boolean,
 *   workers: WorkerSeen[],
 *   settledMs: number,
 *   panes: PaneRead[],
 * }} Seen what the probe writes into `#result`
 * @typedef {{ panes: readonly string[], deadlineMs: number, quietMs: number, expect: "boot" | "error" }} ProbeOptions
 */

/** The text the page puts in its root when it cannot start (web/boot.js). */
export const COULD_NOT_START = "The page could not start";

/** Runs at the head of the page: records each Worker the page makes in `window.__bootWorkers`. */
function head() {
  /** @type {{ scheme: string, answered: boolean, errors: string[] }[]} */
  const seen = [];
  /** @type {any} */ (window).__bootWorkers = seen;
  const Real = window.Worker;
  /** @type {any} */
  const Wrapped = function (/** @type {string | URL} */ url, /** @type {WorkerOptions | undefined} */ opts) {
    const w = new Real(url, opts);
    /** @type {{ scheme: string, answered: boolean, errors: string[] }} */
    const rec = { scheme: String(url).split(":")[0], answered: false, errors: [] };
    seen.push(rec);
    w.addEventListener("message", () => { rec.answered = true; });
    w.addEventListener("error", (e) => { rec.errors.push(String(e.message || "error event")); });
    return w;
  };
  Wrapped.prototype = Real.prototype;
  window.Worker = Wrapped;
}

/**
 * Runs after the page's script. Waits until the page has settled (booted: its status is set and nothing has changed for
 * `quietMs`; or, for `expect: "error"`, its root says it could not start), then reads the panes asked for.
 * @param {{ panes: readonly string[], deadlineMs: number, quietMs: number, expect: "boot" | "error", couldNotStart: string }} o
 */
async function tail(o) {
  const out = /** @type {HTMLElement} */ (document.getElementById("result"));
  const t0 = performance.now();
  let lastMutation = t0;
  new MutationObserver(() => { lastMutation = performance.now(); }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
  const sleep = (/** @type {number} */ ms) => new Promise((r) => setTimeout(r, ms));
  const root = () => document.getElementById("wb-root");
  const rootText = () => (root()?.textContent ?? "").trim();
  const status = () => (document.querySelector(".wb-status-text")?.textContent ?? "").trim();
  const booted = () => status() !== "" && status() !== "checking..." && document.querySelector(".wb-app") !== null;
  const failed = () => rootText().startsWith(o.couldNotStart);
  const settled = () => performance.now() - lastMutation >= o.quietMs;
  const waitFor = async (/** @type {() => boolean} */ ready) => {
    while (performance.now() - t0 < o.deadlineMs) {
      if (ready() && settled()) return true;
      await sleep(25);
    }
    return false;
  };

  /** @returns {import("./tokens.js").Token[]} */
  const tokensOf = (/** @type {Element} */ el) => {
    /** @type {import("./tokens.js").Token[]} */
    const tokens = [];
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      if (n instanceof Element) {
        /** @type {Record<string, string>} */
        const attrs = {};
        for (const a of n.attributes) attrs[a.name] = a.value;
        tokens.push({ kind: "tag", tag: n.localName.toLowerCase(), attrs });
      } else {
        const text = (n.nodeValue ?? "").replace(/\s+/g, " ").trim();
        if (text) tokens.push({ kind: "text", text });
      }
    }
    return tokens;
  };

  const ok = await waitFor(o.expect === "error" ? failed : booted);
  /** @type {{ name: string, found: boolean, tokens: import("./tokens.js").Token[] }[]} */
  const panes = [];
  if (ok && o.expect === "boot") {
    for (const name of o.panes) {
      const tab = /** @type {HTMLElement | null} */ (document.querySelector(`[role=tab][title="${name}"]`));
      if (!tab) { panes.push({ name, found: false, tokens: [] }); continue; }
      if (tab.getAttribute("aria-selected") !== "true") {
        tab.click();
        await sleep(50);
        await waitFor(() => true);
      }
      const body = tab.closest(".wb-tile")?.querySelector(".wb-body > .wb-pane:not([hidden])");
      panes.push({ name, found: !!body, tokens: body ? tokensOf(body.querySelector(".wb-view") ?? body) : [] });
    }
  }
  /** @type {{ scheme: string, answered: boolean, errors: string[] }[]} */
  const workers = /** @type {any} */ (window).__bootWorkers ?? [];
  const seen = { ua: navigator.userAgent, status: status(), root: rootText().slice(0, 300), booted: ok && o.expect === "boot", workers, settledMs: Math.round(performance.now() - t0), panes };
  out.textContent = JSON.stringify(seen);
  out.setAttribute("data-done", "ok");
}

/**
 * The page with the probe in it: the head script after `<head>` (or at the start), a `<pre id="result">` and the tail script
 * before `</body>` (or at the end). The tail runs in its own `<script>` after the page's, so the page's module-less script has
 * run first (a failure in it is the page's, and the probe still reports it).
 * @param {string} html a `wb bundle` page
 * @param {ProbeOptions} options
 * @returns {string}
 */
export function instrument(html, options) {
  const headTag = html.match(/<head[^>]*>/i);
  const headAt = headTag ? (headTag.index ?? 0) + headTag[0].length : 0;
  const withHead = `${html.slice(0, headAt)}<script>(${head.toString()})();</script>${html.slice(headAt)}`;
  const bodyEnd = withHead.toLowerCase().lastIndexOf("</body>");
  const at = bodyEnd < 0 ? withHead.length : bodyEnd;
  const tailScript = `<pre id="result">probing</pre><script>(${tail.toString()})(${JSON.stringify({ ...options, couldNotStart: COULD_NOT_START })});</script>`;
  return `${withHead.slice(0, at)}${tailScript}${withHead.slice(at)}`;
}

/** @param {string} text @returns {Seen} */
export function parseSeen(text) {
  return JSON.parse(text);
}

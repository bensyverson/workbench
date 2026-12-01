// What goes into the published folder, worked out from the sources: the modules the page's imports reach, the groups
// they are published in, and the entry page. Text in, text out; build.js does the reading and writing.

import { posix } from "node:path";
import { parseModule } from "../../kit/parse/module.js";

/** The Artifact tool sends at most 255 files a call; the first call's page counts as one. */
export const GROUP_LIMIT = 254;

/** What the entry page asks the kit to open. */
export const QUERY = "?workbench=examples/survey/workbench.js";

/** The specifiers of a module's imports and re-exports, in order. @param {string} path @param {string} text */
export function staticImports(path, text) {
  try {
    return /** @type {any} */ (parseModule(text)).body.flatMap((/** @type {any} */ s) => (s.source ? [String(s.source.value)] : []));
  } catch (e) {
    throw new Error(`${path} does not parse: ${e instanceof Error ? e.message : e}`);
  }
}

/**
 * Every module the roots reach, sorted. A page has no resolver for a bare or `node:` specifier, so one is refused.
 * @param {string[]} roots  paths from the repository root
 * @param {(path: string) => Promise<string>} read
 */
export async function importGraph(roots, read) {
  const seen = new Set(roots);
  const queue = [...roots];
  for (let path = queue.pop(); path !== undefined; path = queue.pop()) {
    for (const spec of staticImports(path, await read(path))) {
      const next = posix.join(posix.dirname(path), spec);
      if (!spec.startsWith("./") && !spec.startsWith("../")) throw new Error(`${path} imports "${spec}", which a page cannot load: only relative imports`);
      if (next.startsWith("..")) throw new Error(`${path} imports "${spec}", which leaves the root`);
      if (!seen.has(next)) { seen.add(next); queue.push(next); }
    }
  }
  return [...seen].sort();
}

/** @template T @param {T[]} files @param {number} [limit] @returns {T[][]} */
export function groupFiles(files, limit = GROUP_LIMIT) {
  return Array.from({ length: Math.ceil(files.length / limit) }, (_, i) => files.slice(i * limit, (i + 1) * limit));
}

/**
 * The page to publish, from the kit page's `index.html`: its `#app` markup under a probe panel. The publisher wraps
 * the file in its own doctype, head and body, so it has none.
 * @param {string} indexHtml
 */
export function entryPage(indexHtml) {
  const app = /<div id="app">[\s\S]*?(?=\n<script)/.exec(indexHtml)?.[0];
  if (!app) throw new Error(`kit/page/host/index.html has no <div id="app"> followed by its script`);
  return `<title>Workbench slice probe</title>
<link rel="stylesheet" href="kit/page/host/host.css">
<style>
.probe { position: fixed; left: 12px; bottom: calc(12px + env(safe-area-inset-bottom, 0px)); z-index: 1000; max-width: min(420px, calc(100vw - 24px)); padding: 10px 12px; background: var(--bg, #fff); border: 2px solid var(--ink, #222); box-shadow: 0 4px 18px rgba(0, 0, 0, 0.25); }
.probe pre { max-height: 30vh; overflow: auto; }
</style>
<script>
// Before any module, so a module that does not load is seen too.
window.probeErrors = [];
(function () {
  function note(text) { window.probeErrors.push(String(text)); if (window.probeChanged) window.probeChanged(); }
  addEventListener("error", function (e) {
    var t = e.target;
    if (t && t !== window) note("did not load: " + (t.src || t.href || t.tagName));
    else note(e.message + " (" + e.filename + ":" + e.lineno + ")");
  }, true);
  addEventListener("unhandledrejection", function (e) { note("unhandled: " + (e.reason && e.reason.message || e.reason)); });
  addEventListener("securitypolicyviolation", function (e) { note("blocked by the content security policy: " + e.violatedDirective + " " + e.blockedURI); });
})();
</script>
<section class="probe" aria-label="probe">
  <button id="probe-ask" class="btn sm" disabled>Ask Claude</button> <span id="probe-state" class="dim" role="status">loading…</span>
  <details><summary>Probe results</summary><pre id="probe-out"></pre></details>
</section>
${app}
<script type="module">
  import("./probe.js").then(({ runProbe }) => runProbe({
    document,
    claude: window.claude,
    userAgent: navigator.userAgent,
    search: ${JSON.stringify(QUERY)},
    errors: window.probeErrors,
    onErrors: (update) => { window.probeChanged = update; },
    loadStart: async () => (await import("./kit/page/host/main.js")).start,
    loadKit: async () => ({
      wb: await import("./kit/wb/index.js"),
      sources: await import("./kit/core/sources.js"),
      renderDiagnostics: (await import("./kit/page/host/view-check.js")).renderDiagnostics,
    }),
    fetchFn: (url) => fetch(url, { cache: "no-store" }),
    makeUrl: (text) => URL.createObjectURL(new Blob([text], { type: "text/javascript" })),
    importModule: (url) => import(url),
    now: () => performance.now(),
    sleep: (ms) => new Promise((done) => setTimeout(done, ms)),
    styled: () => getComputedStyle(document.documentElement).getPropertyValue("--ink") !== "",
  })).catch((e) => { document.getElementById("probe-state").textContent = "the probe did not start: " + (e && e.message || e); });
</script>
`;
}

/** The page as the publisher serves it, for a local run. @param {string} page */
export const wrapped = (page) => `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"></head><body>
${page}</body></html>
`;

// What goes into the published folder, worked out from the sources: the modules the page's imports reach, the groups
// they are published in, and the pages. Text in, text out; build.js does the reading and writing.

import { posix } from "node:path";
import { parseModule } from "../../kit/parse/module.js";

/** The Artifact tool sends at most 255 files a call; the first call's page counts as one. */
export const GROUP_LIMIT = 254;

/** What the entry page asks the kit to open. */
export const QUERY = "?workbench=examples/survey/workbench.js";

/** What the published page declares: the request panel's `sample`, and `downloads`, which hands a declared action's file to the viewer. */
export const CAPABILITIES = Object.freeze({ sample: Object.freeze({}), downloads: true });

/** The extensions the publisher infers a served type from. */
const INFERRED = /\.(js|json|css|html|csv|txt)$/;

/** @param {Uint8Array} bytes */
const isText = (bytes) => {
  try { return !new TextDecoder("utf-8", { fatal: true }).decode(bytes).includes("\0"); } catch { return false; }
};

/**
 * The type to tell the publisher, or null where it infers one from the extension. A package names its data files as it
 * likes (a text file may be `.peg`), and the platform refuses a type it does not serve, so any other text is plain text.
 * @param {string} path @param {string | Uint8Array} content
 * @returns {string | null}
 */
export function contentTypeOf(path, content) {
  if (path.endsWith(".mjs")) return "text/javascript";
  if (path.endsWith(".md")) return "text/markdown";
  if (INFERRED.test(path)) return null;
  return typeof content === "string" || isText(content) ? "text/plain" : null;
}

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
 * The page to publish: the kit page's own `#app` markup, opened on the survey and handed the artifact's `claude`. The
 * publisher wraps the file in its own doctype, head and body, so it has none.
 * @param {string} indexHtml  kit/page/host/index.html
 */
export function entryPage(indexHtml) {
  const app = /<div id="app">[\s\S]*?(?=\n<script)/.exec(indexHtml)?.[0];
  if (!app) throw new Error(`kit/page/host/index.html has no <div id="app"> followed by its script`);
  return `<title>Survey Workbench</title>
<link rel="stylesheet" href="kit/page/host/host.css">
${app}
<script type="module">
  import { start } from "./kit/page/host/main.js";
  start({ importModule: (url) => import(url), search: ${JSON.stringify(QUERY)}, claude: window.claude });
</script>
`;
}

/**
 * The page as the publisher serves it, for a local run; `fake` puts the stand-in `claude` (fake-claude.js) before the
 * page's module, as the platform puts its own before any script.
 * @param {string} page @param {{ fake?: boolean }} [options]
 */
export const wrapped = (page, { fake = false } = {}) => `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">${fake ? `<script src="fake-claude.js"></script>` : ""}</head><body>
${page}</body></html>
`;

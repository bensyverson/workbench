// A leg's proposals.js: another signature for an entry, with plain JavaScript adapters between the declared shapes and
// its own. The adapters are the one part of a leg this checker runs as JavaScript; a person reads them.
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/** @import { Problem } from "./source.js" */
/** @typedef {{ why: string, params: Array<[string, unknown]>, returns: unknown, calls?: string, args?: (...a: any[]) => any[], result?: (r: any, ...a: any[]) => unknown }} Proposal */

const DEFINE = new URL("../../../kit/define/index.js", import.meta.url).href;

/**
 * @param {string} dir @param {string[]} entries  the task's entry names
 * @returns {Promise<{ proposals: Record<string, Proposal>, problems: Problem[] }>}
 */
export async function readProposals(dir, entries) {
  const path = join(dir, "proposals.js");
  /** @type {Record<string, Proposal>} */
  const proposals = {};
  /** @type {Problem[]} */
  const problems = [];
  if (!existsSync(path)) return { proposals, problems };
  const bad = (/** @type {string} */ message) => problems.push({ code: "BP120", file: "proposals.js", message });
  const at = mkdtempSync(join(tmpdir(), "bench-port-proposals-"));
  try {
    const copy = join(at, "proposals.mjs");
    writeFileSync(copy, readFileSync(path, "utf8").replace(/(\bfrom\s*)(["'])kit\/define\2/g, `$1"${DEFINE}"`));
    const given = (await import(pathToFileURL(copy).href)).default;
    for (const [name, p] of Object.entries(/** @type {Record<string, any>} */ (given ?? {}))) {
      if (!entries.includes(name)) bad(`'${name}' is not an entry of this task`);
      else if (typeof p?.why !== "string" || !Array.isArray(p.params) || p.params.some((/** @type {unknown} */ x) => !Array.isArray(x) || x.length !== 2) || p.returns === undefined) bad(`'${name}' needs why, params ([["<name>", <type>], …]) and returns, and may give calls, args and result`);
      else proposals[name] = p;
    }
  } catch (e) {
    bad(`it does not load: ${/** @type {Error} */ (e).message}`);
  } finally {
    rmSync(at, { recursive: true, force: true });
  }
  return { proposals, problems };
}

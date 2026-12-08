// The Bench sources a bundled page.html carries (`<script type="application/json" id="wb-docs">`, written by
// crates/wb-bundle), written back out as files, so check.sh and judge.sh can read a leg that delivered only a page.
// A Program document goes at its name; a package's documents go under packages/<package>/.
// Usage: node recover.js <page.html> <dest dir>     Prints the number of files written; writes nothing for none.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** @typedef {{ name: string, text: string, package?: string }} Doc */

/**
 * The documents a page holds; empty when it has none or its JSON does not parse.
 * @param {string} html
 * @returns {Doc[]}
 */
export function docsOf(html) {
  const m = /<script type="application\/json" id="wb-docs">([\s\S]*?)<\/script>/.exec(html);
  if (!m) return [];
  try {
    const list = JSON.parse(m[1]);
    return Array.isArray(list) ? list.filter((d) => typeof d?.name === "string" && typeof d?.text === "string") : [];
  } catch {
    return [];
  }
}

/** @param {string} p a relative path that stays inside its folder */
const safe = (p) => p !== "" && !p.startsWith("/") && !p.split(/[\\/]/).includes("..");

/**
 * Writes the page's documents under `dest`; a document whose path would leave `dest` is skipped.
 * @param {string} pagePath
 * @param {string} dest
 * @returns {number} files written
 */
export function recover(pagePath, dest) {
  let n = 0;
  for (const d of docsOf(readFileSync(pagePath, "utf8"))) {
    const rel = d.package === undefined ? d.name : join("packages", d.package, d.name);
    if (!safe(d.name) || (d.package !== undefined && !safe(d.package))) continue;
    const file = join(dest, rel);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, d.text);
    n++;
  }
  return n;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [page, dest] = process.argv.slice(2);
  if (!page || !dest) {
    console.error("usage: node recover.js <page.html> <dest dir>");
    process.exit(2);
  }
  console.log(recover(page, dest));
}

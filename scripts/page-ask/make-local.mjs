// Puts the stand-in `window.claude` (fake-claude.js) in front of a bundled page, for a local run: node make-local.mjs <page.html> <out.html>
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [page, out] = process.argv.slice(2);
if (!page || !out) {
  console.error("usage: node scripts/page-ask/make-local.mjs <page.html> <out.html>");
  process.exit(2);
}
const fake = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "fake-claude.js"), "utf8");
const html = readFileSync(page, "utf8");
const at = html.indexOf("<script");
if (at < 0) {
  console.error(`${page} holds no script to put the stand-in before`);
  process.exit(1);
}
writeFileSync(out, `${html.slice(0, at)}<script>${fake}</script>\n${html.slice(at)}`);
console.log(`wrote ${out}`);

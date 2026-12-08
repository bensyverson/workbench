// node scripts/lens-bench-shots/build.mjs <bundled.html> <out.html>
// Copies a `wb bundle` page and injects driver.mjs before its last </body>.
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [from, to] = process.argv.slice(2);
if (!from || !to) {
  console.error("usage: node scripts/lens-bench-shots/build.mjs <bundled.html> <out.html>");
  process.exit(2);
}
const driver = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "driver.mjs"), "utf8");
const html = readFileSync(from, "utf8");
const at = html.lastIndexOf("</body>");
if (at < 0) {
  console.error("no </body> in the page");
  process.exit(2);
}
writeFileSync(to, `${html.slice(0, at)}<script>\n${driver}</script>\n${html.slice(at)}`);

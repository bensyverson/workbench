// Writes the probe's publishable folder and lists its files in the groups they are published in.
//
// Usage: node scripts/slice-probe/build.js <dir> [--json]

import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { importedPackages } from "../../kit/core/sources.js";
import { readListed, servedRoot } from "../wb/package-files.js";
import { entryPage, groupFiles, importGraph, wrapped } from "./layout.js";

const repo = fileURLToPath(new URL("../../", import.meta.url));
const SURVEY = "examples/survey";
/** The page's own module, the two the kit imports by URL (main.js's LoadEnv.urls), and what probe-wb.js is handed. */
const ROOTS = ["kit/page/host/main.js", "kit/define/index.js", "kit/workbench/index.js", "kit/wb/index.js", "kit/core/sources.js", "kit/page/host/view-check.js"];
/** The probe's own modules, published at the folder's root. */
const PROBE = ["probe.js", "probe-code.js", "probe-wb.js"];

const read = (/** @type {string} */ path) => readFile(join(repo, path), "utf8");

/** Each file of the folder by its path in it, but the pages. @returns {Promise<Map<string, string | Uint8Array>>} */
async function contents() {
  /** @type {Map<string, string | Uint8Array>} */
  const files = new Map();
  for (const path of [...await importGraph(ROOTS, read), "kit/page/host/host.css", "LICENSE", "kit/vendor/acorn/LICENSE"]) files.set(path, await readFile(join(repo, path)));
  for (const name of PROBE) files.set(name, await readFile(new URL(name, import.meta.url)));
  const workbench = await read(`${SURVEY}/workbench.js`);
  files.set(`${SURVEY}/workbench.js`, workbench);
  const root = servedRoot(join(repo, SURVEY));
  for (const name of importedPackages(workbench)) {
    const pkg = await readListed(join(repo, SURVEY, name), root);
    if (pkg.diagnostics.length) throw new Error(pkg.diagnostics.map((d) => d.message).join("\n"));
    for (const [path, content] of Object.entries(pkg.files)) files.set(`${SURVEY}/${name}/${path}`, content);
  }
  return files;
}

async function main() {
  const args = process.argv.slice(2);
  const dirs = args.filter((a) => a !== "--json");
  if (dirs.length !== 1 || dirs[0].startsWith("-")) {
    console.error("usage: node scripts/slice-probe/build.js <dir> [--json]");
    process.exit(2);
  }
  const out = resolve(dirs[0]);
  await mkdir(out, { recursive: true });
  if ((await readdir(out)).length) {
    console.error(`slice-probe: ${out} is not empty: name a new folder, so no file of an earlier build is published`);
    process.exit(2);
  }
  /** @param {string} path @param {string | Uint8Array} content */
  const put = async (path, content) => {
    await mkdir(dirname(join(out, path)), { recursive: true });
    await writeFile(join(out, path), content);
  };
  const files = await contents();
  for (const [path, content] of files) await put(path, content);
  const page = entryPage(await read("kit/page/host/index.html"));
  await put("index.html", page);
  await put("local.html", wrapped(page));

  const listed = [...files].map(([path, content]) => ({
    path,
    size: typeof content === "string" ? Buffer.byteLength(content) : content.byteLength,
    // the publisher infers a type from the extension, and may not know this one
    ...(path.endsWith(".mjs") ? { contentType: "text/javascript" } : /(^|\/)LICENSE$/.test(path) ? { contentType: "text/plain" } : {}),
  }));
  const groups = groupFiles(listed);
  if (args.includes("--json")) {
    console.log(JSON.stringify({ root: out, page: "index.html", groups }));
    return;
  }
  const bytes = (/** @type {{ size: number }[]} */ g) => g.reduce((n, f) => n + f.size, 0);
  for (const [i, group] of groups.entries()) {
    console.log(`group ${i + 1} of ${groups.length}: ${group.length} files, ${bytes(group)} bytes`);
    for (const f of group) console.log(`${String(f.size).padStart(8)}  ${f.path}${f.contentType ? `  (${f.contentType})` : ""}`);
  }
  console.log(`${listed.length} files, ${bytes(listed)} bytes beside the page ${join(out, "index.html")}`);
}

await main();

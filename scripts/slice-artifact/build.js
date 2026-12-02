// Writes the slice's publishable folder and lists its files in the groups they are published in.
//
// Usage: node scripts/slice-artifact/build.js <new folder> [--json]

import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { importedPackages } from "../../kit/core/sources.js";
import { readListed, servedRoot } from "../wb/package-files.js";
import { builtEntries, checkManifest, galleryPage, sharedFolders, withoutRefusals } from "./gallery.js";
import { CAPABILITIES, entryPage, groupFiles, importGraph, wrapped } from "./layout.js";

const USAGE = "usage: node scripts/slice-artifact/build.js <new folder> [--gallery] [--json]";
const repo = fileURLToPath(new URL("../../", import.meta.url));
const SURVEY = "examples/survey";
/** The page's own module, and the two a package or a workbench file imports by URL (main.js's LoadEnv.urls). */
const ROOTS = ["kit/page/host/main.js", "kit/define/index.js", "kit/workbench/index.js"];
/** What the page fetches or links, and the licenses of what is published. The README is the prompt's guide. */
const FETCHED = ["kit/page/host/host.css", "kit/workbench/README.md", "LICENSE", "kit/vendor/acorn/LICENSE"];

const read = (/** @type {string} */ path) => readFile(join(repo, path), "utf8");

/**
 * A composition's files by their path under `to`: its workbench file and the packages that file imports, or, with
 * `alone`, the package in `from` and nothing else; with `lean`, each package without its refusal modules.
 * @param {string} from  folder from the repository root @param {string} to  folder in the build @param {boolean} [alone] @param {boolean} [lean]
 */
async function composition(from, to, alone = false, lean = false) {
  /** @type {Map<string, string | Uint8Array>} */
  const files = new Map();
  const root = servedRoot(join(repo, from));
  /** @param {string} dir @param {string} prefix */
  const addPackage = async (dir, prefix) => {
    const pkg = await readListed(join(repo, dir), root);
    if (pkg.diagnostics.length) throw new Error(pkg.diagnostics.map((d) => d.message).join("\n"));
    for (const [path, content] of Object.entries(lean ? withoutRefusals(pkg.files) : pkg.files)) files.set(`${prefix}/${path}`, content);
  };
  if (alone) {
    await addPackage(from, to);
    return files;
  }
  const workbench = await read(`${from}/workbench.js`);
  files.set(`${to}/workbench.js`, workbench);
  for (const name of importedPackages(workbench)) await addPackage(`${from}/${name}`, `${to}/${name}`);
  return files;
}

/**
 * Each file of the folder by its path in it, but the pages: the kit, then the survey or, for the gallery, each distinct
 * package folder once.
 * @param {{ from: string, to: string, alone: boolean }[]} [gallery]  sharedFolders' copies
 */
async function contents(gallery) {
  /** @type {Map<string, string | Uint8Array>} */
  const files = new Map();
  for (const path of [...await importGraph(ROOTS, read), ...FETCHED]) files.set(path, await readFile(join(repo, path)));
  const parts = gallery ? await Promise.all(gallery.map((c) => composition(c.from, c.to, c.alone, true))) : [await composition(SURVEY, SURVEY)];
  for (const part of parts) for (const [path, content] of part) files.set(path, content);
  return files;
}

/** What the publisher is told of a file whose type it may not infer. @param {string} path */
const typeOf = (path) => (path.endsWith(".mjs") ? "text/javascript" : path.endsWith(".md") ? "text/markdown" : /(^|\/)LICENSE$/.test(path) ? "text/plain" : null);

async function main() {
  const args = process.argv.slice(2);
  const dirs = args.filter((a) => a !== "--json" && a !== "--gallery");
  if (dirs.length !== 1 || dirs[0].startsWith("-")) {
    console.error(USAGE);
    process.exit(2);
  }
  const out = resolve(dirs[0]);
  await mkdir(out, { recursive: true });
  if ((await readdir(out)).length) {
    console.error(`slice-artifact: ${out} is not empty: name a new folder, so no file of an earlier build is published`);
    process.exit(2);
  }
  /** @param {string} path @param {string | Uint8Array} content */
  const put = async (path, content) => {
    await mkdir(dirname(join(out, path)), { recursive: true });
    await writeFile(join(out, path), content);
  };
  const manifest = args.includes("--gallery") ? JSON.parse(await read("examples/gallery/gallery.json")) : undefined;
  if (manifest) checkManifest(manifest);
  const gallery = manifest && builtEntries(manifest);
  /** @type {Record<string, string[]>} */
  const imports = {};
  for (const e of gallery?.filter((/** @type {any} */ x) => !x.preset) ?? []) imports[e.name] = importedPackages(await read(`${e.path}/workbench.js`));
  const plan = gallery ? sharedFolders(gallery, imports) : undefined;
  const files = await contents(plan?.copies);
  for (const [path, content] of files) await put(path, content);
  const host = await read("kit/page/host/index.html");
  const page = gallery && plan ? galleryPage(host, gallery.map((/** @type {any} */ e) => ({ ...e, folder: plan.folders[e.name] }))) : entryPage(host);
  await put("index.html", page);
  // for a local run only: none of these is listed to be published
  await put("local.html", wrapped(page));
  await put("local-fake.html", wrapped(page, { fake: true }));
  await put("fake-claude.js", await readFile(new URL("fake-claude.js", import.meta.url)));

  const listed = [...files].map(([path, content]) => ({
    path,
    size: typeof content === "string" ? Buffer.byteLength(content) : content.byteLength,
    ...(typeOf(path) ? { contentType: /** @type {string} */ (typeOf(path)) } : {}),
  }));
  const groups = groupFiles(listed);
  if (args.includes("--json")) {
    console.log(JSON.stringify({ root: out, page: "index.html", capabilities: CAPABILITIES, groups }));
    return;
  }
  const bytes = (/** @type {{ size: number }[]} */ g) => g.reduce((n, f) => n + f.size, 0);
  for (const [i, group] of groups.entries()) {
    console.log(`group ${i + 1} of ${groups.length}: ${group.length} files, ${bytes(group)} bytes`);
    for (const f of group) console.log(`${String(f.size).padStart(8)}  ${f.path}${f.contentType ? `  (${f.contentType})` : ""}`);
  }
  console.log(`${listed.length} files, ${bytes(listed)} bytes beside the page ${join(out, "index.html")}`);
  console.log(`capabilities ${JSON.stringify(CAPABILITIES)}`);
}

await main();

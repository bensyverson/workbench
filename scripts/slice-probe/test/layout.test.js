import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile, stat, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, posix } from "node:path";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { importGraph, staticImports, groupFiles, entryPage, GROUP_LIMIT, QUERY } from "../layout.js";

const root = new URL("../../../", import.meta.url);
const run = promisify(execFile);
const builder = new URL("../build.js", import.meta.url).pathname;

test("staticImports finds imports and re-exports, and not comments or strings", () => {
  const text = [
    '// import "./comment.js";',
    '/** @import { X } from "./types.js" */',
    'import { a } from "./a.js";',
    'export { b } from "../b.js";',
    'export * from "./c.mjs";',
    'import "./d.js";',
    'const s = "import x from \'./string.js\'";',
    "export const e = 1;",
  ].join("\n");
  assert.deepEqual(staticImports("m.js", text), ["./a.js", "../b.js", "./c.mjs", "./d.js"]);
});

test("importGraph follows relative imports from every root, once each, sorted", async () => {
  const files = /** @type {Record<string, string>} */ ({
    "kit/a/main.js": 'import "./x.js"; import "../b/y.js";',
    "kit/a/x.js": 'import "../b/y.js";',
    "kit/b/y.js": "export const y = 1;",
    "kit/c/root.js": 'export * from "../a/x.js";',
    "kit/d/unused.js": "",
  });
  const got = await importGraph(["kit/a/main.js", "kit/c/root.js"], async (p) => files[p]);
  assert.deepEqual(got, ["kit/a/main.js", "kit/a/x.js", "kit/b/y.js", "kit/c/root.js"]);
});

test("importGraph refuses a specifier a page cannot load, and one that leaves the root", async () => {
  for (const bad of ["node:fs", "acorn", "../../out.js"]) {
    await assert.rejects(importGraph(["kit/m.js"], async () => `import "${bad}";`), new RegExp(bad.replace(/[./]/g, "\\$&")));
  }
});

test("groupFiles keeps order and the limit", () => {
  const files = Array.from({ length: 600 }, (_, i) => i);
  const groups = groupFiles(files);
  assert.ok(GROUP_LIMIT <= 255);
  assert.ok(groups.every((g) => g.length <= GROUP_LIMIT));
  assert.deepEqual(groups.flat(), files);
  assert.equal(groups.length, Math.ceil(600 / GROUP_LIMIT));
  assert.deepEqual(groupFiles([1, 2, 3], 2), [[1, 2], [3]]);
  assert.deepEqual(groupFiles([]), []);
});

test("entryPage is the kit page's markup without a document skeleton or the page's own script", async () => {
  const page = entryPage(await readFile(new URL("kit/page/host/index.html", root), "utf8"));
  assert.doesNotMatch(page, /<!doctype|<html|<\/?head>|<body|<\/body>/i);
  assert.match(page, /<title>[^<]+<\/title>/);
  assert.match(page, /href="kit\/page\/host\/host\.css"/);
  for (const id of ["app", "status", "diag", "views", "up-folder", "probe-ask", "probe-out"]) assert.match(page, new RegExp(`id="${id}"`));
  assert.doesNotMatch(page, /from "\.\/main\.js"/);
  assert.match(page, /import\("\.\/kit\/page\/host\/main\.js"\)/);
  assert.ok(page.includes(JSON.stringify(QUERY)));
  for (const need of ["loadKit:", 'import("./kit/wb/index.js")', 'import("./kit/core/sources.js")', 'import("./kit/page/host/view-check.js")', "makeUrl:", "fetchFn:"]) assert.ok(page.includes(need), need);
});

test("entryPage pins the probe panel in view, so nothing can scroll the button away", async () => {
  const page = entryPage(await readFile(new URL("../../../kit/page/host/index.html", import.meta.url), "utf8"));
  assert.match(page, /\.probe \{[^}]*position: fixed/);
  assert.doesNotMatch(page, /<details open>/);
});

test("entryPage refuses a page whose markup it cannot find", () => {
  assert.throws(() => entryPage("<html><body></body></html>"), /app/);
});

test("the build command writes a folder closed under its imports, and lists it in groups", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "slice-probe-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { stdout } = await run(process.execPath, [builder, dir, "--json"]);
  const out = JSON.parse(stdout);
  assert.equal(out.root, dir);
  assert.equal(out.page, "index.html");
  const paths = out.groups.flat().map((/** @type {any} */ f) => f.path);
  assert.equal(new Set(paths).size, paths.length);
  assert.ok(out.groups.every((/** @type {any[]} */ g) => g.length <= 255));
  assert.equal(await readFile(join(dir, "LICENSE"), "utf8"), await readFile(new URL("LICENSE", root), "utf8"));
  for (const p of ["LICENSE", "examples/survey/site/LICENSE", "examples/survey/diagnostics/LICENSE", "kit/page/host/main.js", "kit/page/host/host.css", "kit/vendor/acorn/LICENSE","kit/define/index.js", "kit/workbench/index.js", "probe.js", "probe-code.js", "probe-wb.js", "kit/wb/index.js", "kit/core/sources.js", "kit/page/host/view-check.js","examples/survey/workbench.js", "examples/survey/site/wb-package.json", "examples/survey/diagnostics/list.js", "examples/survey/rover/rover.runtime.js", "examples/survey/tally/examples/log.js"]) assert.ok(paths.includes(p), p);
  assert.ok(!paths.includes("index.html") && !paths.includes("local.html"));
  assert.ok(!paths.some((/** @type {string} */ p) => /\/test\/|README|prerelease|\.d\.ts$/.test(p)));
  for (const f of out.groups.flat()) {
    assert.equal((await stat(join(dir, f.path))).size, f.size, f.path);
    assert.equal(f.contentType, f.path.endsWith(".mjs") ? "text/javascript" : /(^|\/)LICENSE$/.test(f.path) ? "text/plain" : undefined);
    if (/^(kit\/|probe)/.test(f.path) && /\.m?js$/.test(f.path)) {
      for (const spec of staticImports(f.path, await readFile(join(dir, f.path), "utf8"))) assert.ok(paths.includes(posix.join(posix.dirname(f.path), spec)), `${f.path} imports ${spec}`);
    }
  }
  const page = await readFile(join(dir, "index.html"), "utf8");
  const local = await readFile(join(dir, "local.html"), "utf8");
  // what the entry page imports as it runs is published too
  const imported = [...page.matchAll(/import\("\.\/([^"]+)"\)/g)].map((m) => m[1]);
  assert.ok(imported.includes("kit/wb/index.js") && imported.includes("probe.js"));
  for (const p of imported) assert.ok(paths.includes(p), p);
  assert.match(local, /^<!doctype html>/);
  assert.ok(local.includes(page));
});

test("the build command prints each file with its size, by group", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "slice-probe-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { stdout } = await run(process.execPath, [builder, dir]);
  assert.match(stdout, /^group 1 of \d+: \d+ files, \d+ bytes$/m);
  assert.match(stdout, /^ *\d+ {2}kit\/page\/host\/main\.js$/m);
});

test("the build command refuses a folder with something in it, and no folder", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "slice-probe-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  await writeFile(join(dir, "keep.txt"), "keep");
  await assert.rejects(run(process.execPath, [builder, dir]), (/** @type {any} */ e) => e.code === 2 && /not empty/.test(e.stderr));
  assert.equal(await readFile(join(dir, "keep.txt"), "utf8"), "keep");
  await assert.rejects(run(process.execPath, [builder]), (/** @type {any} */ e) => e.code === 2 && /usage/.test(e.stderr));
});

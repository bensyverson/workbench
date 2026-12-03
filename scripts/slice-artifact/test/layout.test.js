// What goes into the publishable folder: the modules, the files the page fetches, the entry page and the local pages.
import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile, stat, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, posix } from "node:path";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { importGraph, staticImports, groupFiles, entryPage, wrapped, contentTypeOf, GROUP_LIMIT, QUERY, CAPABILITIES } from "../layout.js";

const root = new URL("../../../", import.meta.url);
const run = promisify(execFile);
const builder = new URL("../build.js", import.meta.url).pathname;
const hostPage = () => readFile(new URL("kit/page/host/index.html", root), "utf8");

test("contentTypeOf names the type of every file the publisher would not infer one for from its extension", () => {
  const text = "S <- [0-9]+";
  for (const path of ["gallery/a/p/data/g.peg", "gallery/a/p/data/words.dict", "gallery/a/p/data/notes", "p/shader.glsl", "kit/vendor/acorn/LICENSE"]) assert.equal(contentTypeOf(path, text), "text/plain", path);
  assert.equal(contentTypeOf("p/data/g.peg", new TextEncoder().encode(text)), "text/plain", "bytes that are text");
  assert.equal(contentTypeOf("kit/x.mjs", ""), "text/javascript");
  assert.equal(contentTypeOf("kit/workbench/README.md", ""), "text/markdown");
  for (const path of ["a.js", "p/wb-package.json", "kit/page/host/host.css", "index.html", "p/glasses.csv", "p/data/words.txt"]) assert.equal(contentTypeOf(path, text), null, path);
  assert.equal(contentTypeOf("p/data/blob.bin", new Uint8Array([0, 159, 146, 150])), null, "bytes that are no text are not called text");
});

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
  assert.ok(GROUP_LIMIT <= 254, "the first publish call carries the page too");
  assert.ok(groups.every((g) => g.length <= GROUP_LIMIT));
  assert.deepEqual(groups.flat(), files);
  assert.equal(groups.length, Math.ceil(600 / GROUP_LIMIT));
  assert.deepEqual(groupFiles([1, 2, 3], 2), [[1, 2], [3]]);
  assert.deepEqual(groupFiles([]), []);
});

test("the entry page is the kit page on the survey, handed window.claude, with no document skeleton", async () => {
  const kit = await hostPage();
  const page = entryPage(kit);
  assert.doesNotMatch(page, /<!doctype|<html|<\/?head>|<body|<\/body>/i);
  assert.match(page, /<title>Survey Workbench<\/title>/);
  assert.match(page, /href="kit\/page\/host\/host\.css"/);
  assert.ok(page.includes(/** @type {RegExpExecArray} */ (/<div id="app">[\s\S]*?(?=\n<script)/.exec(kit))[0]), "the kit page's own markup");
  assert.match(page, /import \{ start \} from "\.\/kit\/page\/host\/main\.js"/);
  assert.ok(page.includes(`search: ${JSON.stringify(QUERY)}`));
  assert.match(page, /claude: window\.claude\b/);
  assert.doesNotMatch(page, /claude\.sample|fake|probe/);
  assert.deepEqual(CAPABILITIES, { sample: {}, downloads: true });
});

test("entryPage refuses a page whose markup it cannot find", () => {
  assert.throws(() => entryPage("<html><body></body></html>"), /app/);
});

test("a local page wraps the entry page, and the fake one defines claude before any module", async () => {
  const page = entryPage(await hostPage());
  const plain = wrapped(page);
  assert.match(plain, /^<!doctype html>/);
  assert.ok(plain.includes(page));
  assert.doesNotMatch(plain, /fake-claude/);
  const fake = wrapped(page, { fake: true });
  assert.ok(fake.includes(page));
  assert.ok(fake.indexOf('<script src="fake-claude.js"></script>') < fake.indexOf('type="module"'));
  assert.ok(fake.includes('<script src="fake-claude.js"></script>'));
});

test("the build writes a folder closed under its imports, with what the page fetches, and lists no local file", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "slice-artifact-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { stdout } = await run(process.execPath, [builder, dir, "--json"]);
  const out = JSON.parse(stdout);
  assert.deepEqual([out.root, out.page, out.capabilities], [dir, "index.html", { sample: {}, downloads: true }]);
  const paths = out.groups.flat().map((/** @type {any} */ f) => f.path);
  assert.equal(new Set(paths).size, paths.length);
  assert.ok(out.groups.every((/** @type {any[]} */ g) => g.length <= GROUP_LIMIT));
  const needed = ["LICENSE", "kit/vendor/acorn/LICENSE", "examples/survey/site/LICENSE", "examples/survey/diagnostics/LICENSE",
    "kit/page/host/main.js", "kit/page/host/ask-panel.js", "kit/agent/ask.js", "kit/agent/tool.js", "kit/wb/index.js", "kit/page/host/host.css",
    "kit/define/index.js", "kit/workbench/index.js", "kit/workbench/README.md", "examples/survey/workbench.js", "examples/survey/site/wb-package.json",
    "examples/survey/diagnostics/list.js", "examples/survey/rover/rover.runtime.js", "examples/survey/tally/examples/log.js"];
  for (const p of needed) assert.ok(paths.includes(p), p);
  assert.ok(!paths.some((/** @type {string} */ p) => /\.html$|fake|\/test\/|prerelease|\.d\.ts$/.test(p)));
  assert.deepEqual(paths.filter((/** @type {string} */ p) => p.endsWith(".md")), ["kit/workbench/README.md"]);
  assert.equal(await readFile(join(dir, "LICENSE"), "utf8"), await readFile(new URL("LICENSE", root), "utf8"));
  for (const f of out.groups.flat()) {
    assert.equal((await stat(join(dir, f.path))).size, f.size, f.path);
    assert.equal(f.contentType, f.path.endsWith(".mjs") ? "text/javascript" : f.path.endsWith(".md") ? "text/markdown" : /(^|\/)LICENSE$/.test(f.path) ? "text/plain" : undefined, f.path);
    if (f.path.startsWith("kit/") && /\.m?js$/.test(f.path)) {
      for (const spec of staticImports(f.path, await readFile(join(dir, f.path), "utf8"))) assert.ok(paths.includes(posix.join(posix.dirname(f.path), spec)), `${f.path} imports ${spec}`);
    }
  }
  const page = await readFile(join(dir, "index.html"), "utf8");
  assert.equal(page, entryPage(await hostPage()));
  assert.equal(await readFile(join(dir, "local.html"), "utf8"), wrapped(page));
  assert.equal(await readFile(join(dir, "local-fake.html"), "utf8"), wrapped(page, { fake: true }));
  assert.equal(await readFile(join(dir, "fake-claude.js"), "utf8"), await readFile(new URL("../fake-claude.js", import.meta.url), "utf8"));
});

test("the build prints each file with its size, by group", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "slice-artifact-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { stdout } = await run(process.execPath, [builder, dir]);
  assert.match(stdout, /^group 1 of \d+: \d+ files, \d+ bytes$/m);
  assert.match(stdout, /^ *\d+ {2}kit\/page\/host\/main\.js$/m);
  assert.match(stdout, /capabilities \{"sample":\{\},"downloads":true\}/);
});

test("the build refuses a folder with something in it, and no folder", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "slice-artifact-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  await writeFile(join(dir, "keep.txt"), "keep");
  await assert.rejects(run(process.execPath, [builder, dir]), (/** @type {any} */ e) => e.code === 2 && /not empty/.test(e.stderr));
  assert.equal(await readFile(join(dir, "keep.txt"), "utf8"), "keep");
  await assert.rejects(run(process.execPath, [builder]), (/** @type {any} */ e) => e.code === 2 && /usage/.test(e.stderr));
});

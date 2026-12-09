// What goes into the publishable folder: the modules, the files the page fetches, the entry page and the local pages.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { importGraph, staticImports, groupFiles, entryPage, wrapped, contentTypeOf, GROUP_LIMIT, QUERY, CAPABILITIES } from "../layout.js";

const root = new URL("../../../", import.meta.url);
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

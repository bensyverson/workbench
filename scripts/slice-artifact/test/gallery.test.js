// The gallery: its manifest's rules, the query each composition opens with, the page, and the built folder.
import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, stat, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { GROUP_LIMIT } from "../layout.js";
import { checkManifest, galleryQuery, galleryPage, RESERVED_NAMES } from "../gallery.js";

const root = new URL("../../../", import.meta.url);
const run = promisify(execFile);
const builder = new URL("../build.js", import.meta.url).pathname;
const entry = (/** @type {object} */ over = {}) => ({ name: "a-b1", title: "A", about: "x", path: "examples/a", ...over });

test("checkManifest accepts ASCII names and refuses reserved, odd, repeated and incomplete ones", () => {
  assert.doesNotThrow(() => checkManifest([entry(), entry({ name: "Z9" })]));
  for (const name of ["settings", "sidebar", "customize", "upgrade", "downloads", "comment-12", "a b", "é", "a_b", "", "x/y"]) {
    assert.throws(() => checkManifest([entry({ name })]), /name/, name);
  }
  assert.ok(RESERVED_NAMES.includes("settings"));
  assert.throws(() => checkManifest([entry(), entry()]), /twice|repeat|duplicate/);
  assert.throws(() => checkManifest([entry({ title: "" })]), /title/);
  assert.throws(() => checkManifest([entry({ path: undefined })]), /path/);
  assert.throws(() => checkManifest([]), /empty|no composition/);
});

test("galleryQuery opens a workbench file, or a package alone on its preset", () => {
  assert.equal(galleryQuery(entry()), "?workbench=gallery/a-b1/workbench.js");
  assert.equal(galleryQuery(entry({ preset: "lens/examples/bench.js" })), "?packages=gallery/a-b1/&preset=lens%2Fexamples%2Fbench.js");
});

test("galleryPage titles the page, lists every composition, reloads on a change and has no document skeleton", async () => {
  const kit = await readFile(new URL("kit/page/host/index.html", root), "utf8");
  const entries = [entry(), entry({ name: "second", title: "Second", preset: "p/x.js" })];
  const page = galleryPage(kit, entries);
  assert.match(page, /^<title>Workbench Gallery<\/title>/);
  assert.doesNotMatch(page, /<!doctype|<html|<body/i);
  assert.match(page, /claude: window\.claude\b/);
  assert.match(page, /location\.reload\(\)/);
  assert.match(page, /location\.hash/);
  for (const e of entries) assert.ok(page.includes(JSON.stringify(e.name)) && page.includes(JSON.stringify(galleryQuery(e))));
});

test("the gallery build holds every composition under gallery/<name>/, within the group limit, and the survey build is unchanged", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "gallery-artifact-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { stdout } = await run(process.execPath, [builder, dir, "--gallery", "--json"]);
  const out = JSON.parse(stdout);
  assert.deepEqual([out.page, out.capabilities], ["index.html", { sample: {}, downloads: true }]);
  assert.ok(out.groups.every((/** @type {any[]} */ g) => g.length <= GROUP_LIMIT));
  const paths = out.groups.flat().map((/** @type {any} */ f) => f.path);
  assert.equal(new Set(paths).size, paths.length);
  const manifest = JSON.parse(await readFile(new URL("examples/gallery/gallery.json", root), "utf8"));
  checkManifest(manifest);
  for (const e of manifest) {
    assert.ok(paths.some((/** @type {string} */ p) => p.startsWith(`gallery/${e.name}/`)), e.name);
    if (!e.preset) assert.ok(paths.includes(`gallery/${e.name}/workbench.js`), e.name);
  }
  assert.ok(paths.includes("kit/page/host/main.js") && paths.includes("kit/workbench/README.md"));
  assert.equal(paths.filter((/** @type {string} */ p) => p === "kit/page/host/main.js").length, 1, "the kit page once");
  assert.ok(!paths.some((/** @type {string} */ p) => /^examples\//.test(p)), "nothing of examples/ outside gallery/");
  for (const f of out.groups.flat()) assert.equal((await stat(join(dir, f.path))).size, f.size, f.path);
  assert.match(await readFile(join(dir, "index.html"), "utf8"), /<title>Workbench Gallery<\/title>/);
});

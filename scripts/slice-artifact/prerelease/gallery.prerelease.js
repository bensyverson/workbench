// The gallery: its manifest's rules, the query each composition opens with, the page, and the built folder.
import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, stat, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { GROUP_LIMIT } from "../layout.js";
import { readPackageDir } from "../../pkg/dir.js";
import { originChanges, recordArrival, textOf } from "../../../kit/package/index.js";
import { KIT_VERSION } from "../../../kit/define/version.js";
import { checkManifest, galleryQuery, galleryPage, sharedFolders, builtEntries, withoutRefusals, LEFT_OUT, RESERVED_NAMES } from "../gallery.js";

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

test("galleryQuery points a preset entry at its shared folder when it has one", () => {
  assert.equal(galleryQuery(entry({ name: "b", preset: "p/x.js", folder: "a-b1/p" })), "?packages=gallery/a-b1/p/&preset=p%2Fx.js");
});

test("sharedFolders gives entries over one package one folder: a workbench's own copy first, else the first preset entry's", () => {
  const entries = [
    entry({ name: "wb", path: "examples/g/wb" }),
    entry({ name: "wb-a", path: "examples/g/wb/pkg", preset: "pkg/a.js" }),
    entry({ name: "wb-b", path: "examples/g/wb/pkg", preset: "pkg/b.js" }),
    entry({ name: "solo-a", path: "examples/s", preset: "s/a.js" }),
    entry({ name: "solo-b", path: "examples/s", preset: "s/b.js" }),
    entry({ name: "solo-c", path: "examples/other", preset: "o/c.js" }),
  ];
  const { folders, copies } = sharedFolders(entries, { wb: ["pkg"] });
  assert.deepEqual(folders, { "wb-a": "wb/pkg", "wb-b": "wb/pkg", "solo-a": "solo-a", "solo-b": "solo-a", "solo-c": "solo-c" });
  assert.deepEqual(copies, [
    { from: "examples/g/wb", to: "gallery/wb", alone: false },
    { from: "examples/s", to: "gallery/solo-a", alone: true },
    { from: "examples/other", to: "gallery/solo-c", alone: true },
  ]);
});

test("the gallery build serves each package folder once, and every preset entry's query resolves to a built folder", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "gallery-artifact-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { stdout } = await run(process.execPath, [builder, dir, "--gallery", "--json"]);
  const paths = JSON.parse(stdout).groups.flat().map((/** @type {any} */ f) => f.path);
  const manifest = JSON.parse(await readFile(new URL("examples/gallery/gallery.json", root), "utf8"));
  const page = await readFile(join(dir, "index.html"), "utf8");
  const list = JSON.parse(/const entries = (\[.*\]);/.exec(page)?.[1] ?? "null");
  assert.deepEqual(list.map((/** @type {any} */ e) => e.name), builtEntries(manifest).map((/** @type {any} */ e) => e.name), "names and order kept");
  for (const e of list.filter((/** @type {any} */ x) => x.query.startsWith("?packages="))) {
    const folder = /packages=([^&]+)/.exec(e.query)?.[1] ?? "";
    assert.ok(paths.some((/** @type {string} */ p) => p.startsWith(folder)), `${e.name}: ${folder}`);
  }
  assert.ok(manifest.filter((/** @type {any} */ e) => /^grotesk-/.test(e.name)).length > 2);
  assert.ok(!paths.some((/** @type {string} */ p) => /^gallery\/grotesk-/.test(p)), "no folder per grotesk preset");
  const grotesk = list.filter((/** @type {any} */ e) => e.name.startsWith("grotesk-")).map((/** @type {any} */ e) => e.query.replace(/&preset.*/, ""));
  assert.equal(new Set(grotesk).size, 1, "one folder for every grotesk preset");
});

test("builtEntries leaves out the trial entries by name and keeps the order of the rest", () => {
  const entries = [entry({ name: "a" }), entry({ name: "strings-layout" }), entry({ name: "b" }), entry({ name: "strings-parser-r2" })];
  assert.deepEqual(builtEntries(entries).map((e) => e.name), ["a", "b"]);
  assert.deepEqual(LEFT_OUT, ["strings-parser-r2", "strings-layout", "survey"]);
});

test("withoutRefusals drops the refusals a manifest lists, and their files, and nothing else", () => {
  const enc = new TextEncoder();
  const manifest = { name: "p", examples: ["examples/a.js"], refusals: [{ module: "refusals/r.js", code: "A001" }], tests: [{ name: "t" }], files: { "a.js": "sha256-x", "examples/a.js": "sha256-y", "refusals/r.js": "sha256-z" } };
  const files = { "wb-package.json": enc.encode(JSON.stringify(manifest, null, 2)), "a.js": enc.encode("a"), "examples/a.js": enc.encode("e"), "refusals/r.js": enc.encode("r") };
  const out = withoutRefusals(files);
  assert.deepEqual(Object.keys(out).sort(), ["a.js", "examples/a.js", "wb-package.json"]);
  const m = JSON.parse(new TextDecoder().decode(out["wb-package.json"]));
  assert.equal(m.refusals, undefined);
  assert.deepEqual(Object.keys(m.files), ["a.js", "examples/a.js"]);
  assert.deepEqual([m.examples, m.tests, m.name], [manifest.examples, manifest.tests, "p"]);
  const plain = { "wb-package.json": enc.encode('{"name":"q","files":{}}'), "a.js": enc.encode("a") };
  assert.deepEqual(withoutRefusals(plain), plain, "a package with no refusals is unchanged");
});

test("a package with an origin is built whole, so what arrived unmodified still reads unmodified", async () => {
  // lens bench lists refusal modules; as vendored, its origin names them
  const own = readPackageDir(new URL("examples/gallery/lens-bench/lensbench", root).pathname);
  const arrived = await recordArrival(own, { source: "lensbench", kitVersion: KIT_VERSION });
  const files = /** @type {Record<string, string | Uint8Array>} */ (arrived.files);
  assert.ok(Object.keys(files).some((p) => p.startsWith("refusals/")));
  const out = withoutRefusals(files);
  const manifest = JSON.parse(/** @type {string} */ (textOf(out["wb-package.json"])));
  assert.equal(originChanges(manifest)?.modified, false);
  assert.deepEqual(manifest.origin, arrived.manifest?.origin, "the record is what arrived");
  assert.deepEqual(Object.keys(out).sort(), Object.keys(files).sort(), "every file the manifest lists is there");
  // one with no origin is still built without them
  assert.ok(!Object.keys(withoutRefusals(own)).some((p) => p.startsWith("refusals/")));
});

test("the gallery build holds no refusal module and no left-out entry, and a package's manifest lists none", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "gallery-artifact-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { stdout } = await run(process.execPath, [builder, dir, "--gallery", "--json"]);
  const files = JSON.parse(stdout).groups.flat();
  assert.ok(!files.some((/** @type {any} */ f) => /\/refusals\//.test(f.path)));
  assert.ok(!files.some((/** @type {any} */ f) => /^gallery\/strings-/.test(f.path)));
  for (const f of files.filter((/** @type {any} */ x) => x.path.startsWith("gallery/") && x.path.endsWith("/wb-package.json"))) {
    const m = JSON.parse(await readFile(join(dir, f.path), "utf8"));
    assert.equal(m.refusals, undefined, f.path);
    for (const p of Object.keys(m.files)) assert.ok(files.some((/** @type {any} */ x) => x.path === f.path.replace(/wb-package\.json$/, p)), `${f.path} lists ${p}`);
  }
  const page = await readFile(join(dir, "index.html"), "utf8");
  assert.ok(!/strings-parser-r2|strings-layout|"survey"/.test(page));
  assert.ok(files.length <= 500, `${files.length} files: the platform refuses a version over 511`);
  const grammars = files.filter((/** @type {any} */ f) => f.path.endsWith(".peg"));
  assert.equal(grammars.length, 6, "the playground's grammars, at the paths its manifest lists");
  for (const f of grammars) assert.equal(f.contentType, "text/plain", f.path);
  for (const f of files.filter((/** @type {any} */ x) => !x.contentType)) assert.match(f.path, /\.(js|json|css|html|csv|txt)$/, `${f.path} has no contentType`);
});

test("the gallery build publishes nothing of the command line's preview, which the page never runs, and keeps what the agent does", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "gallery-artifact-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const { stdout } = await run(process.execPath, [builder, dir, "--gallery", "--json"]);
  const paths = JSON.parse(stdout).groups.flat().map((/** @type {any} */ f) => f.path);
  const preview = ["wb/index", "wb/preview", "wb/topics", "panel/index", "panel/report", "panel/picture", "panel/paint", "panel/canvas", "panel/font", "panel/png", "panel/codes"].map((m) => `kit/${m}.js`);
  assert.deepEqual(paths.filter((/** @type {string} */ p) => preview.includes(p)), []);
  for (const p of ["kit/wb/play.js", "kit/wb/check.js", "kit/wb/check-rows.js", "kit/wb/show.js", "kit/wb/format.js", "kit/panel/ui.js", "kit/panel/solve.js"]) assert.ok(paths.includes(p), p);
  assert.ok(paths.length <= 490, `${paths.length} files: little room under the platform's 511 a version`);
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
  for (const e of builtEntries(/** @type {{ name: string, preset?: string }[]} */ (manifest))) {
    // a preset entry may share another entry's folder: the test below checks where its query points
    if (!e.preset) assert.ok(paths.includes(`gallery/${e.name}/workbench.js`), e.name);
  }
  assert.ok(paths.includes("kit/page/host/main.js") && paths.includes("kit/workbench/README.md"));
  assert.equal(paths.filter((/** @type {string} */ p) => p === "kit/page/host/main.js").length, 1, "the kit page once");
  assert.ok(!paths.some((/** @type {string} */ p) => /^examples\//.test(p)), "nothing of examples/ outside gallery/");
  for (const f of out.groups.flat()) assert.equal((await stat(join(dir, f.path))).size, f.size, f.path);
  assert.match(await readFile(join(dir, "index.html"), "utf8"), /<title>Workbench Gallery<\/title>/);
});

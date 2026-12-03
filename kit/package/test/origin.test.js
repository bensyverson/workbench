// A package's `origin`: its shape (K002), what "modified" is derived from, arrival and "mine".
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkManifest, checkPackage, hashText, fileHashes, originChanges, recordArrival, removeLastOrigin, folderSource, MANIFEST_PATH } from "../index.js";
import { KIT_VERSION } from "../../define/version.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";
import { validFiles } from "./helpers.js";

const HASH = `sha256-${"A".repeat(43)}=`;
const ENTRY = Object.freeze({ source: "somewhere", name: "x", version: "0.1.0", license: null, files: { "x.dialect.js": HASH } });
const grotesk = () => readPackageDir(new URL("../../../examples/gallery/grotesk/grotesk", import.meta.url).pathname);

/** @param {unknown} origin */
const shape = async (origin) => checkManifest((await validFiles({ origin }))[MANIFEST_PATH]);
/** @param {Record<string, string | Uint8Array>} files @returns {any} */
const manifestOf = (files) => JSON.parse(String(files[MANIFEST_PATH]));
/** @param {Record<string, string | Uint8Array>} files @param {string} [source] */
const arrive = (files, source = "grotesk") => recordArrival(files, { source, kitVersion: KIT_VERSION });
/** The files with the manifest rewritten by `edit`. @param {Record<string, string | Uint8Array>} files @param {(m: any) => void} edit */
const withManifest = (files, edit) => { const m = manifestOf(files); edit(m); return { ...files, [MANIFEST_PATH]: JSON.stringify(m) }; };
/** The files after changing `path` and rehashing it, as hash.js would. @param {Record<string, string | Uint8Array>} files @param {string} path @param {string} text */
const edited = async (files, path, text) => {
  const h = await hashText(text);
  return { ...withManifest(files, (m) => { m.files[path] = h; }), [path]: text };
};

test("a manifest with a well-formed origin is clean, with a license of null or an expression", async () => {
  for (const origin of [[ENTRY], [ENTRY, { ...ENTRY, license: "MIT OR Apache-2.0", source: "https://example.org/x.wb.json" }]]) {
    const r = await shape(origin);
    assert.deepEqual(r.diagnostics, []);
    assert.deepEqual(r.manifest?.origin, origin);
  }
});

const without = (/** @type {string} */ key) => Object.fromEntries(Object.entries(ENTRY).filter(([k]) => k !== key));
/** @type {[string, unknown, RegExp][]} */
const BAD = [
  ["not an array", ENTRY, /"origin" must be/],
  ["empty", [], /"origin" must be/],
  ["an entry that is no object", ["x"], /origin\[0\]/],
  ["an unknown key in an entry", [{ ...ENTRY, author: "me" }], /unknown key "author"/],
  ["no source", [without("source")], /origin\[0\]"?\.source/],
  ["an empty source", [{ ...ENTRY, source: " " }], /\.source/],
  ["a source of two lines", [{ ...ENTRY, source: "a\nb" }], /\.source/],
  ["a bad name", [{ ...ENTRY, name: "X y" }], /\.name/],
  ["a bad version", [{ ...ENTRY, version: "1" }], /\.version/],
  ["no license key", [without("license")], /\.license/],
  ["a bad license", [{ ...ENTRY, license: "all mine, thanks" }], /\.license/],
  ["files not an object", [{ ...ENTRY, files: [] }], /\.files/],
  ["a bad file path", [{ ...ENTRY, files: { "../x.js": HASH } }], /\.\.\/x\.js/],
  ["a dotfile", [{ ...ENTRY, files: { ".env": HASH } }], /\.env/],
  ["a bad hash", [{ ...ENTRY, files: { "x.js": "sha256-no" } }], /hash/],
  ["a bad second entry", [ENTRY, { ...ENTRY, version: 2 }], /origin\[1\]/],
];
for (const [what, origin, message] of BAD) {
  test(`origin that is ${what} is K002 with a fix`, async () => {
    const r = await shape(origin);
    assert.equal(r.manifest, null);
    assert.deepEqual([...new Set(r.diagnostics.map((d) => d.code))], ["K002"]);
    assert.match(r.diagnostics.map((d) => d.message).join("\n"), message);
    assert.ok(r.diagnostics.every((d) => d.fix));
  });
}

test("a tool's package may have an origin", () => {
  const text = JSON.stringify({ name: "x", version: "0.1.0", kit: "0.5", entry: { tool: "x.tool.js" }, files: { "x.tool.js": HASH }, origin: [ENTRY] });
  assert.deepEqual(checkManifest(text).diagnostics, []);
});

test("fileHashes hashes every file but the manifest and dotfiles", async () => {
  const files = await validFiles();
  const hashes = await fileHashes({ ...files, ".DS_Store": "junk" });
  assert.deepEqual(hashes, manifestOf(files).files);
});

test("a package with no origin has no changes to speak of", async () => {
  assert.equal(originChanges(manifestOf(await validFiles())), null);
});

test("arrival on grotesk keeps every file and every other manifest field, and appends one entry", async () => {
  const from = grotesk();
  const r = await arrive(from);
  assert.deepEqual(r.diagnostics, []);
  assert.ok(r.files);
  const before = manifestOf(from);
  const { origin, ...rest } = manifestOf(r.files);
  assert.deepEqual(rest, before);
  assert.deepEqual(Object.keys(rest), Object.keys(before), "keys keep their order");
  assert.deepEqual(origin, [{ source: "grotesk", name: "grotesk", version: before.version, license: before.license ?? null, files: before.files }]);
  assert.deepEqual(r.appended, origin[0]);
  for (const p of Object.keys(from)) if (p !== MANIFEST_PATH) assert.equal(r.files[p], from[p]);
  assert.deepEqual((await checkPackage(r.files, { kitVersion: KIT_VERSION })).diagnostics, []);
  assert.equal(originChanges(manifestOf(r.files))?.modified, false);
});

test("arrival appends nothing when the package matches its last entry, and keeps the manifest byte for byte", async () => {
  const once = (await arrive(grotesk())).files ?? {};
  const twice = await arrive(once, "elsewhere");
  assert.equal(twice.appended, null);
  assert.equal(twice.files?.[MANIFEST_PATH], once[MANIFEST_PATH]);
});

test("a modified package that arrives again gets a second entry, which describes what arrived", async () => {
  const once = (await arrive(await validFiles({ kit: KIT_VERSION }), "first")).files ?? {};
  const changed = await edited(once, "lib/noise.js", "export const noise = 2;\n");
  const r = await arrive(changed, "second");
  const { origin, files } = manifestOf(r.files ?? {});
  assert.deepEqual(origin.map((/** @type {any} */ e) => e.source), ["first", "second"]);
  assert.deepEqual(origin[1].files, files);
});

test("modified is derived: an edit makes it so, and reverting it unmakes it", async () => {
  const once = (await arrive(await validFiles({ kit: KIT_VERSION }))).files ?? {};
  const original = String(once["lib/noise.js"]);
  const changed = await edited(once, "lib/noise.js", "export const noise = 2;\n");
  assert.deepEqual(originChanges(manifestOf(changed)), { modified: true, fields: [], changed: ["lib/noise.js"], added: [], removed: [] });
  const reverted = await edited(changed, "lib/noise.js", original);
  assert.equal(originChanges(manifestOf(reverted))?.modified, false);
});

test("modified looks at name, version, license and files, and no other field", async () => {
  const once = (await arrive(await validFiles({ kit: KIT_VERSION }))).files ?? {};
  const of = (/** @type {(m: any) => void} */ edit) => originChanges(manifestOf(withManifest(once, edit)));
  assert.deepEqual(of((m) => { m.name = "y"; })?.fields, ["name"]);
  assert.deepEqual(of((m) => { m.version = "9.0.0"; })?.fields, ["version"]);
  assert.deepEqual(of((m) => { m.license = "MIT"; })?.fields, ["license"]);
  assert.deepEqual(of((m) => { m.files["new.txt"] = HASH; delete m.files["lib/noise.js"]; }), { modified: true, fields: [], changed: [], added: ["new.txt"], removed: ["lib/noise.js"] });
  assert.equal(of((m) => { m.description = "other"; m.examples = []; m.kit = "9.9"; })?.modified, false);
});

test("originChanges compares the hashes it is given, so an edit nobody rehashed is seen", async () => {
  const once = (await arrive(await validFiles({ kit: KIT_VERSION }))).files ?? {};
  const stale = { ...once, "lib/noise.js": "export const noise = 3;\n" };
  assert.deepEqual(originChanges(manifestOf(stale), await fileHashes(stale))?.changed, ["lib/noise.js"]);
});

test("arrival refuses a package whose manifest does not describe its files, and says what to do", async () => {
  const files = await validFiles({ kit: KIT_VERSION });
  for (const [code, bad] of /** @type {[string, Record<string, string>][]} */ ([
    ["K006", { ...files, "lib/noise.js": "changed\n" }],
    ["K005", { ...files, "extra.txt": "extra" }],
    ["K004", Object.fromEntries(Object.entries(files).filter(([p]) => p !== "lib/noise.js"))],
    ["K001", { "x.js": "" }],
    ["K002", withManifest(files, (m) => { m.colour = 1; })],
  ])) {
    const r = await arrive(bad);
    assert.equal(r.files, null, code);
    assert.equal(r.appended, null);
    assert.ok(r.diagnostics.some((d) => d.code === code && d.fix), code);
  }
});

test("arrival takes a package this kit cannot load, as long as its manifest describes its files, and warns", async () => {
  const r = await arrive(await validFiles({ kit: "0.1" }));
  assert.ok(r.files);
  assert.deepEqual(r.diagnostics, []);
  assert.deepEqual(r.warnings.map((d) => d.code), ["K003"]);
  assert.equal(r.appended?.version, "0.1.0");
});

test("arrival refuses a source that is empty or more than one line", async () => {
  for (const source of ["", "  ", "a\nb"]) await assert.rejects(arrive(await validFiles({ kit: KIT_VERSION }), source), /source/);
});

test("removing the last origin entry keeps the earlier ones and every other field", async () => {
  const once = (await arrive(await validFiles({ kit: KIT_VERSION }), "first")).files ?? {};
  const twice = (await arrive(await edited(once, "lib/noise.js", "export const noise = 2;\n"), "second")).files ?? {};
  const r = removeLastOrigin(String(twice[MANIFEST_PATH]));
  assert.equal(r.removed?.source, "second");
  assert.equal(r.remaining, 1);
  const m = JSON.parse(r.text ?? "");
  assert.deepEqual(m.origin.map((/** @type {any} */ e) => e.source), ["first"]);
  assert.deepEqual({ ...m, origin: 0 }, { ...manifestOf(twice), origin: 0 });
  const last = removeLastOrigin(r.text ?? "");
  assert.equal(last.remaining, 0);
  assert.ok(!Object.hasOwn(JSON.parse(last.text ?? ""), "origin"), "an empty list is no list");
  assert.deepEqual(checkManifest(last.text ?? "").diagnostics, []);
});

test("removing an origin from a package with none changes nothing, and a bad manifest is refused", async () => {
  const text = (await validFiles())[MANIFEST_PATH];
  assert.deepEqual(removeLastOrigin(text), { text: null, removed: null, remaining: 0, diagnostics: [] });
  const bad = removeLastOrigin("{");
  assert.equal(bad.text, null);
  assert.equal(bad.diagnostics[0].code, "K001");
});

test("a manifest's byte order mark survives a rewrite", async () => {
  const files = await validFiles({ kit: KIT_VERSION });
  const r = await arrive({ ...files, [MANIFEST_PATH]: `\ufeff${files[MANIFEST_PATH]}` });
  const text = String(r.files?.[MANIFEST_PATH]);
  assert.equal(text.charCodeAt(0), 0xfeff);
  assert.equal(removeLastOrigin(text).text?.charCodeAt(0), 0xfeff);
});

test("the default source is a folder's own name, never its path, and never the home folder's name", () => {
  assert.equal(folderSource("/Users/someone/work/grotesk/", "/Users/someone"), "grotesk");
  assert.equal(folderSource("/Users/someone", "/Users/someone"), "a local folder");
  assert.equal(folderSource("/Users/someone/", "/Users/someone"), "a local folder");
  assert.equal(folderSource("/", "/Users/someone"), "a local folder");
});

test("the default source never gives the home folder's name in another case, and is always a source", () => {
  assert.equal(folderSource("/users/SomeOne", "/Users/someone"), "a local folder");
  assert.equal(folderSource("/Users/someone/two\nlines", "/Users/someone"), "a local folder");
  assert.equal(folderSource("/Users/someone/ ", "/Users/someone"), "a local folder");
});

// The manifest's `license`: an SPDX license expression, its syntax checked and the license text held as LICENSE
// (project/2026-12-01-packages-extend-vendor-fork-license.md). The packages here are a third party's, under their own
// licenses; the last test is over the kit's example packages.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { checkManifest, checkPackage, loadPackage, hashText, readBundle, writeBundle, textOf } from "../index.js";
import { KIT_VERSION } from "../../define/version.js";
import { readListed, servedRoot } from "../../../scripts/wb/package-files.js";

const H = "sha256-" + "A".repeat(43) + "=";
/** @param {Record<string, unknown>} [over] @param {string[]} [paths] */
const manifest = (over = {}, paths = ["a.js", "b.js", "LICENSE"]) => JSON.stringify({ name: "a", version: "1.0.0", kit: "0.4", entry: { dialect: "a.js", grammar: "b.js" }, files: Object.fromEntries(paths.map((p) => [p, H])), ...over });
const codes = (/** @type {{ diagnostics: { code: string }[] }} */ r) => r.diagnostics.map((d) => d.code);

test("a license expression is taken: an identifier, +, a LicenseRef, AND, OR, WITH and parentheses", () => {
  for (const license of [
    "MIT", "Apache-2.0", "BSD-3-Clause", "0BSD", "GPL-2.0+", "LicenseRef-acme", "LicenseRef-Acme.Terms-2",
    "MIT OR Apache-2.0", "MIT AND CC-BY-4.0", "Apache-2.0 WITH LLVM-exception", "GPL-2.0+ WITH Classpath-exception-2.0",
    "(MIT OR Apache-2.0) AND CC0-1.0", "((MIT))", "( MIT OR LicenseRef-a ) AND (ISC OR GPL-3.0-only WITH GCC-exception-3.1)",
    "(".repeat(20000) + "MIT" + ")".repeat(20000),
  ]) {
    const r = checkManifest(manifest({ license }));
    assert.deepEqual(codes(r), [], license.slice(0, 80));
    assert.equal(r.manifest?.license, license);
  }
});

test("K002: a license that is not an SPDX expression, with a fix", () => {
  for (const license of [
    "", " ", "Apache 2.0", "MIT/Apache-2.0", "MIT, ISC", "MIT or Apache-2.0", "MIT OR", "OR MIT", "OR", "and", "MIT with x",
    "(MIT", "MIT)", "()", "MIT (ISC)", "(MIT) (ISC)", "(MIT) WITH LLVM-exception", "MIT WITH", "MIT WITH (x)", "MIT WITH x+",
    "MIT WITH LicenseRef-x", "A WITH b WITH c", "+", "MIT+ +", "MIT++", "MIT +", "LicenseRef-", "LicenseRef-x+",
    "SEE LICENSE IN LICENSE.md", "MIT\nOR ISC",
  ]) {
    const r = checkManifest(manifest({ license }));
    assert.deepEqual(codes(r), ["K002"], JSON.stringify(license));
    assert.match(r.diagnostics[0].message, /"license"/);
    assert.ok(r.diagnostics[0].fix.includes("SPDX"), r.diagnostics[0].fix);
    assert.equal(r.manifest, null);
  }
  for (const license of [3, null, ["MIT"], { type: "MIT" }]) assert.deepEqual(codes(checkManifest(manifest({ license }))), ["K002"], JSON.stringify(license));
});

test("K004: a declared license needs LICENSE at the package root, listed in files", () => {
  for (const paths of [["a.js", "b.js"], ["a.js", "b.js", "LICENSE.md"], ["a.js", "b.js", "docs/LICENSE"], ["a.js", "b.js", "license"]]) {
    const r = checkManifest(manifest({ license: "Apache-2.0" }, paths));
    assert.deepEqual(codes(r), ["K004"], paths.join());
    assert.match(r.diagnostics[0].message, /"license".*LICENSE.*"files"/);
    assert.match(r.diagnostics[0].fix, /hash\.js/);
    assert.equal(r.manifest, null);
  }
  // what must still load: no license, with or without a LICENSE file
  assert.deepEqual(codes(checkManifest(manifest({}, ["a.js", "b.js"]))), []);
  assert.deepEqual(codes(checkManifest(manifest({}))), []);
});

const TOOL = `import { defineTool } from "kit/define";
export const errors = defineTool("errors", { reads: ["diagnostics"], views: { list: { panel: "./list.js" } } });
`;
const PANEL = `export function layout({ diagnostics }, ui) { return ui.col({}, ui.text(String(diagnostics.length))); }
export const previews = { clean: { snapshot: { diagnostics: [] } } };
`;

/** A tool's package. @param {Record<string, unknown>} over @param {Record<string, string>} [more] @returns {Promise<Record<string, string>>} */
async function toolFiles(over, more = {}) {
  const sources = { "errors.tool.js": TOOL, "list.js": PANEL, ...more };
  /** @type {Record<string, string>} */
  const hashes = {};
  for (const [p, t] of Object.entries(sources)) hashes[p] = await hashText(t);
  return { ...sources, "wb-package.json": JSON.stringify({ name: "errors", version: "0.1.0", kit: KIT_VERSION, entry: { tool: "errors.tool.js" }, modules: ["list.js"], files: hashes, ...over }) };
}

/** @param {Record<string, string>} given */
const load = (given) => loadPackage(given, {
  importModule: async (path) => import(`data:text/javascript;base64,${Buffer.from(given[path].replaceAll('"kit/define"', JSON.stringify(new URL("../../define/index.js", import.meta.url).href))).toString("base64")}`),
});

test("the loaded package gives its license, null when it declares none", async () => {
  const licensed = await load(await toolFiles({ license: "MIT OR Apache-2.0" }, { LICENSE: "both texts\n" }));
  assert.deepEqual(codes(licensed), [], JSON.stringify(licensed.diagnostics));
  assert.equal(licensed.license, "MIT OR Apache-2.0");
  const unlicensed = await load(await toolFiles({}));
  assert.deepEqual(codes(unlicensed), []);
  assert.equal(unlicensed.license, null);
});

test("the license text is hashed like any listed file: edited K006, gone K004", async () => {
  const given = await toolFiles({ license: "Apache-2.0" }, { LICENSE: "the text\n" });
  assert.deepEqual(codes(await checkPackage(given, { kitVersion: KIT_VERSION })), []);
  const edited = await load({ ...given, LICENSE: "other terms\n" });
  assert.deepEqual(codes(edited), ["K006"]);
  assert.equal(edited.license, "Apache-2.0", "a package that does not load still says what it declares, as it does its name");
  const { LICENSE: _, ...without } = given;
  assert.deepEqual(codes(await checkPackage(without, { kitVersion: KIT_VERSION })), ["K004"]);
});

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
const EXAMPLES = readdirSync(join(ROOT, "examples"), { recursive: true, encoding: "utf8" })
  // gallery/ holds blind trial legs as their agents left them: unlicensed, and hash-listed, so not edited to fit
  .filter((p) => p.endsWith("wb-package.json") && !p.startsWith("gallery"))
  // only the JS kit's manifests name an `entry`; a Bench package's (crates/wb-package) does not
  .filter((p) => "entry" in JSON.parse(readFileSync(join(ROOT, "examples", p), "utf8")))
  .map((p) => join(ROOT, "examples", dirname(p))).sort();

test("every example package declares MIT and holds the kit's LICENSE, read as the page reads it and as a bundle", async () => {
  assert.ok(EXAMPLES.length >= 10, `${EXAMPLES.length} packages`);
  const text = readFileSync(join(ROOT, "LICENSE"), "utf8");
  for (const dir of EXAMPLES) {
    const fetched = await readListed(dir, servedRoot(dir));
    assert.deepEqual(fetched.diagnostics, [], dir);
    for (const files of [fetched.files, readBundle(writeBundle(fetched.files)).files ?? {}]) {
      const r = await checkPackage(files, { kitVersion: KIT_VERSION });
      assert.deepEqual(r.diagnostics, [], dir);
      assert.equal(r.manifest?.license, "MIT", dir);
      assert.equal(textOf(files.LICENSE), text, dir);
    }
  }
});

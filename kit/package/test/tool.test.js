// A package that is a tool: `entry.tool` and no Dialect (project/2026-11-30-tool-package-draft.md). The tool here is a
// lesson's errors list, which no game has.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as define from "../../define/index.js";
import { loadPackage, checkManifest, hashText, elementModulePath, packageReference } from "../index.js";

const TOOL = `import { defineTool } from "kit/define";
export const errors = defineTool("errors", { reads: ["diagnostics"], acts: ["reveal"], views: { list: { panel: "./list.js", label: "Errors" } } });
`;
const PANEL = `export function layout({ diagnostics }, ui) { return ui.col({}, ui.text(String(diagnostics.length))); }
export const previews = { clean: { snapshot: { diagnostics: [] } } };
`;
const SOURCES = { "errors.tool.js": TOOL, "list.js": PANEL };

/** @param {Record<string, unknown>} [over] @param {Record<string, string>} [sources] */
async function files(over = {}, sources = SOURCES) {
  /** @type {Record<string, string>} */
  const hashes = {};
  for (const [p, t] of Object.entries(sources)) hashes[p] = await hashText(t);
  const manifest = { name: "errors", version: "0.1.0", kit: define.KIT_VERSION, description: "the errors of a lesson", entry: { tool: "errors.tool.js" }, modules: ["list.js"], files: hashes, ...over };
  return { ...sources, "wb-package.json": JSON.stringify(manifest) };
}
/** The host's importer, by data: URL, kit/define by file URL. @param {Record<string, string>} given */
const importer = (given) => async (/** @type {string} */ path) => {
  const text = given[path].replaceAll('"kit/define"', JSON.stringify(new URL("../../define/index.js", import.meta.url).href));
  return import(`data:text/javascript;base64,${Buffer.from(text).toString("base64")}`);
};
/** @param {Record<string, unknown>} [over] @param {Record<string, string>} [sources] */
async function load(over, sources) {
  const given = await files(over, sources);
  return loadPackage(given, { importModule: importer(given) });
}
const codes = (/** @type {{ diagnostics: { code: string }[] }} */ r) => r.diagnostics.map((d) => d.code);

test("a package with entry.tool loads to a tool, with no Dialect, Grammar, UI or Runtime", async () => {
  const p = await load();
  assert.deepEqual(codes(p), [], JSON.stringify(p.diagnostics));
  assert.equal(p.tool?.name, "errors");
  assert.deepEqual([p.dialect, p.grammar, p.ui, p.runtime], [null, null, null, null]);
  assert.deepEqual([p.examples, p.refusals, p.tests, p.foreign], [[], [], [], []]);
  assert.match(String(p.content), /^sha256-/);
});

test("a Dialect package still has no tool", async () => {
  const { SRC } = await import("./helpers.js");
  const sources = { "x.dialect.js": SRC["x.dialect.js"] };
  const p = await load({ name: "x", entry: { dialect: "x.dialect.js", grammar: "x.dialect.js" }, modules: [] }, sources);
  assert.equal(p.tool, null);
});

test("K002: a tool manifest takes no Dialect entry, examples, refusals, tests or foreign", async () => {
  for (const over of [
    { entry: { tool: "errors.tool.js", dialect: "errors.tool.js" } },
    { entry: { tool: "errors.tool.js", ui: "errors.tool.js" } },
    { entry: { tool: "errors.tool.js", runtime: "errors.tool.js" } },
    { examples: ["list.js"] },
    { refusals: [{ module: "list.js", code: "L004" }] },
    { tests: [] },
    { foreign: [] },
  ]) {
    const { manifest, diagnostics } = checkManifest((await files(over))["wb-package.json"]);
    assert.equal(manifest, null, JSON.stringify(over));
    assert.deepEqual([...new Set(diagnostics.map((d) => d.code))], ["K002"], JSON.stringify(over));
    assert.ok(diagnostics.every((d) => d.fix));
  }
  assert.equal(checkManifest((await files())["wb-package.json"]).diagnostics.length, 0);
});

test("K008: the tool entry exports exactly one tool, named as the package", async () => {
  assert.deepEqual(codes(await load({}, { ...SOURCES, "errors.tool.js": "export const errors = 1;\n" })), ["K008"]);
  const two = `${TOOL}export const other = defineTool("errors", { views: { v: { panel: "./list.js" } } });\n`;
  assert.deepEqual(codes(await load({}, { ...SOURCES, "errors.tool.js": two })), ["K008"]);
  const renamed = await load({ name: "other" });
  assert.deepEqual(codes(renamed), ["K008"]);
  assert.match(renamed.diagnostics[0].message, /"errors".*"other"/);
});

test("K011: a tool that is refused as it is defined says so", async () => {
  const p = await load({}, { ...SOURCES, "errors.tool.js": 'import { defineTool } from "kit/define";\nexport const errors = defineTool("errors", { reads: ["parts"], views: { list: { panel: "./list.js" } } });\n' });
  assert.deepEqual(codes(p), ["K011"]);
  assert.match(p.diagnostics[0].message, /U024/);
});

test("modules is exactly the panel files the tool names: K015 and K016", async () => {
  const missing = await load({ modules: undefined });
  assert.deepEqual(codes(missing), ["K015"]);
  assert.match(missing.diagnostics[0].message, /list\.js/);
  const extra = await load({ modules: ["list.js", "extra.js"] }, { ...SOURCES, "extra.js": "export const x = 1;\n" });
  assert.deepEqual(codes(extra), ["K016"]);
});

test("a panel is named from the tool module, as an import in it would be", async () => {
  const given = await files({ entry: { tool: "src/errors.tool.js" }, modules: ["src/list.js"] }, { "src/errors.tool.js": TOOL, "src/list.js": PANEL });
  assert.equal(elementModulePath(given, "./list.js").path, "src/list.js");
  const p = await loadPackage(given, { importModule: importer(given) });
  assert.deepEqual(codes(p), [], JSON.stringify(p.diagnostics));
});

test("a tool's reference says what it reads, does and shows", async () => {
  const text = packageReference(/** @type {any} */ (await load()));
  for (const said of [/# errors 0\.1\.0/, /tool/, /diagnostics/, /reveal/, /list/]) assert.match(text, said);
});

// Which package folders a workbench file asks for (sources.js importedPackages): the one list wb reads folders by and the
// page fetches by. On the survey, and a file written for the cases.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { importedPackages, importedSpecifiers, fetchPackage } from "../sources.js";
import { loadWorkbench } from "../load.js";
import { env } from "../../page/host/test/examples-fixture.js";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
/** A fetch over the repo's files, at http://host/<repo path>. */
const fetchRepo = async (/** @type {string} */ url) => new Response(readFileSync(ROOT + new URL(url).pathname.slice(1)));

test("a package a file only re-exports is one it needs, in each form of export from", () => {
  assert.deepEqual(importedPackages(`export * from "one"; export { a } from "two"; export * as three from "three"; export { default } from "four";`), ["one", "two", "three", "four"]);
});

test("each package is named once, in the order first named; kit/, a plain export and a dynamic import name none", () => {
  const text = `import { a } from "alpha";\nexport { b } from "beta";\nexport * from "alpha";\nimport "beta";\nimport { workbench } from "kit/workbench";\nexport * from "kit/workbench";\nconst c = 1; export { c };\nexport const d = () => import("delta");`;
  assert.deepEqual(importedPackages(text), ["alpha", "beta"]);
});

test("a path or a URL names no package folder, so nothing is fetched for it; the specifiers keep it", () => {
  const text = `import "./a.js"; export * from "../b.js"; import "/c.js"; import "https:elsewhere.example"; import "\\\\\\\\elsewhere.example"; export * from "e"; export * from "kit/workbench";`;
  assert.deepEqual(importedPackages(text), ["e"]);
  assert.deepEqual(importedSpecifiers(text), ["./a.js", "../b.js", "/c.js", "https:elsewhere.example", "\\\\elsewhere.example", "e"]);
});

test("a name a URL would read as another place than the folder beside the file names no package", () => {
  // each of these, appended to the file's URL, is its folder, its parent, the host's root or the file itself
  const odd = ["", " ..", "\u0001..", "\t\t", "%2e%2e", "%2E.", "?q", "#h", "e "];
  const text = [...odd, "e"].map((s) => `import ${JSON.stringify(s)};`).join("\n");
  assert.deepEqual(importedPackages(text), ["e"]);
  assert.deepEqual(importedSpecifiers(text), [...odd, "e"]);
});

test("the folders the page fetches for a file that re-exports a package are the ones it loads with", async () => {
  const text = `import { workbench } from "kit/workbench";\nimport { lens } from "lens";\nexport * as tallied from "tally";\nexport default () => workbench("w").part(lens("a")).show("controls");\n`;
  const dirs = { lens: "examples/lens", tally: "examples/survey/tally" };
  assert.deepEqual(importedPackages(text), ["lens", "tally"]);
  const fetched = await Promise.all(importedPackages(text).map((n) => fetchPackage(`http://host/${dirs[/** @type {keyof typeof dirs} */ (n)]}`, fetchRepo)));
  const loaded = await loadWorkbench({ packages: Object.fromEntries(fetched.map((p) => [p.label, p.files])), glue: { path: "workbench.js", text } }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
});

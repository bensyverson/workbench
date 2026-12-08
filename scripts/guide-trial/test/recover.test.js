// recover.js: the Bench sources a bundled page.html carries, written back out as files.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, existsSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { docsOf, recover } from "../recover.js";

// The shape crates/wb-bundle writes: `<` escaped as <, package documents carrying their package name.
const docs = [
  { name: "program.bench", text: 'bench 1\nuse "epi" { Outbreak }\n// a < b\n' },
  { name: "epi.bench", text: "bench 1\n", package: "epi" },
  { name: "wb-package.json", text: '{"name":"epi"}', package: "epi" },
];
const json = JSON.stringify(docs).replaceAll("<", "\\u003c");
const page = `<!doctype html><title>x</title>\n<script type="application/octet-stream" id="wb-wasm">AAAA</script>\n<script type="application/json" id="wb-docs">${json}</script>\n<script type="module">const wbDocs = 1;</script>`;

test("docsOf reads the wb-docs element and undoes the escaping", () => {
  const got = docsOf(page);
  assert.equal(got.length, 3);
  assert.equal(got[0].text, docs[0].text);
});

test("docsOf is empty for a page with no wb-docs element, and for broken JSON", () => {
  assert.deepEqual(docsOf("<html></html>"), []);
  assert.deepEqual(docsOf('<script type="application/json" id="wb-docs">[{</script>'), []);
});

test("recover writes a Program at its name and a package's files under packages/<package>/", () => {
  const out = mkdtempSync(join(tmpdir(), "recover-"));
  const src = join(out, "page.html");
  writeFileSync(src, page);
  const dest = join(out, "recovered");
  const n = recover(src, dest);
  assert.equal(n, 3);
  assert.equal(readFileSync(join(dest, "program.bench"), "utf8"), docs[0].text);
  assert.equal(readFileSync(join(dest, "packages/epi/epi.bench"), "utf8"), "bench 1\n");
  assert.ok(existsSync(join(dest, "packages/epi/wb-package.json")));
});

test("recover writes nothing for a page without sources, and refuses a name that climbs out", () => {
  const out = mkdtempSync(join(tmpdir(), "recover-"));
  writeFileSync(join(out, "p.html"), "<html></html>");
  assert.equal(recover(join(out, "p.html"), join(out, "r")), 0);
  assert.ok(!existsSync(join(out, "r")));
  const evil = JSON.stringify([{ name: "../x.bench", text: "bad" }, { name: "ok.bench", text: "ok" }]);
  writeFileSync(join(out, "e.html"), `<script type="application/json" id="wb-docs">${evil}</script>`);
  assert.equal(recover(join(out, "e.html"), join(out, "r2")), 1);
  assert.deepEqual(readdirSync(join(out, "r2")), ["ok.bench"]);
  mkdirSync(join(out, "r3"));
});

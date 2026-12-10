// The CDN loader, end to end in node: boots the page `wb bundle --loader` wrote from the package files beside it, the way
// a browser would from jsDelivr: the loader's own <script src> tags decide which files run, and a URL under the pinned
// package path is served from the folder. Then it presses Download and checks the single-file page it offers holds the
// same core that core.js carried.
//
// usage: node scripts/loader-e2e/check.mjs <folder wb bundle --loader wrote> [single-file page of the same inputs]
// What it cannot show: a real browser's CSP, CORS for the module script, or the blob worker (the fake DOM has no Worker,
// so the page runs its core on the main thread, which is the same driver).
import { readFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { pathToFileURL } from "node:url";
import { join } from "node:path";
import assert from "node:assert/strict";
import { El, installDocument } from "../../web/test/fake-dom.mjs";
import { docsOfJson, docsOfPlain } from "../../web/docs.js";

const dir = process.argv[2];
assert.ok(dir, "usage: check.mjs <folder>");

const loader = readFileSync(join(dir, "loader.html"), "utf8");
const manifest = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
const pinned = `https://cdn.jsdelivr.net/npm/${manifest.name}@${manifest.version}/`;

const tags = [...loader.matchAll(/<script\b([^>]*)\bsrc="([^"]+)"[^>]*><\/script>/g)].map((m) => ({ module: /type="module"/.test(m[1]), src: m[2] }));
assert.equal(tags.length, 2, "the loader has two script tags");
for (const t of tags) assert.ok(t.src.startsWith(pinned), `${t.src} is under ${pinned}`);
const fileOf = (t) => join(dir, t.src.slice(pinned.length));

// a file of text is a plain-text element; any other file is base64 in an octet-stream element that names its encoding
const plain = [...loader.matchAll(/<script type="(?:text\/plain|application\/octet-stream)" data-wb-doc="([^"]*)"(?: data-wb-encoding="([^"]*)")?>([\s\S]*?)<\/script>/g)].map((m) => ({ path: m[1], text: m[3], encoding: m[2] ?? null }));
assert.ok(plain.length > 0, "the loader holds its documents as plain text");
assert.ok(!loader.includes("wb-docs"), "and no JSON");
const docList = docsOfPlain(plain);
// With a single-file page of the same inputs as the second argument, the loader's documents are that page's #wb-docs.
if (process.argv[3]) {
  const single = readFileSync(process.argv[3], "utf8");
  const json = /id="wb-docs">(\[[\s\S]*?\])<\/script>/.exec(single);
  assert.ok(json, "the single-file page holds #wb-docs");
  assert.deepEqual(docList, docsOfJson(JSON.parse(json[1])), "the loader's documents are the single-file page's");
}

const root = new El("div");
const doc = installDocument({ "wb-root": root });
doc.plainDocs = plain.map((d) => { const e = new El("script"); e.setAttribute("data-wb-doc", d.path); if (d.encoding !== null) e.setAttribute("data-wb-encoding", d.encoding); e.textContent = d.text; return e; });
doc.head = new El("head");
doc.body.insertAdjacentHTML = (where, html) => { doc.body.inserted = { where, html }; };
const downloads = [];
globalThis.URL.createObjectURL = (b) => { downloads.push(b); return "blob:fake"; };
globalThis.fetch = () => { throw new Error("the page must not fetch: a published artifact blocks it"); };
globalThis.location = { search: "" };
globalThis.window = globalThis;

const until = async (what, f, ms = 15000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

// Classic scripts run first, in order; module scripts after (the browser defers them).
for (const t of tags.filter((x) => !x.module)) (0, eval)(readFileSync(fileOf(t), "utf8"));
assert.equal(typeof globalThis.wbCoreBase64, "string", "core.js handed the core over");
const core = Buffer.from(globalThis.wbCoreBase64, "base64");
for (const t of tags.filter((x) => x.module)) await import(pathToFileURL(fileOf(t)).href);

assert.ok(doc.head.children.some((c) => c.tag === "style" && c.textContent.length > 100), "the page added its stylesheet");
assert.match(doc.body.inserted.html, /wb-held/, "and the held-element filter");
await until("the chrome", () => root.find("textarea").length >= 1);
assert.equal(root.find("textarea")[0].value, docList[0].text, "the editor holds the loader's first document");

root.find("button").find((b) => b.textContent === "Download page").click();
const file = await until("a download", () => downloads.find((b) => b.type === "text/html"));
const html = Buffer.from(await file.arrayBuffer()).toString("utf8");
const inlined = /id="wb-wasm" data-encoding="gzip">([^<]*)</.exec(html);
assert.ok(inlined, "the download inlines its core");
assert.ok(gunzipSync(Buffer.from(inlined[1], "base64")).equals(core), "the download's core is the one core.js carried");
assert.ok(html.includes(docList[0].name), "and the document");
console.log("loader e2e ok");
process.exit(0);

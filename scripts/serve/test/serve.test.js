// The dev server: every response is no-store (so a reload runs the kit on disk), a directory serves its index, and a
// path cannot climb out of the served root.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { serve } from "../serve.js";

/** A folder to serve, and the server over it. @returns {Promise<{ root: string, url: string, close: () => Promise<void> }>} */
async function fixture() {
  const root = mkdtempSync(join(tmpdir(), "wb-serve-"));
  writeFileSync(join(root, "module.js"), "export const answer = 42;\n");
  mkdirSync(join(root, "dir"));
  writeFileSync(join(root, "dir", "index.html"), "<!doctype html><title>index</title>\n");
  mkdirSync(join(root, "empty"));
  // a file beside the root, which a climb would serve
  writeFileSync(join(root, "..", `${basename(root)}-outside.txt`), "outside the root\n");
  const server = await serve({ root, port: 0 });
  return { root, ...server };
}

test("a module is served no-store, with its type", async (t) => {
  const s = await fixture();
  t.after(() => s.close());
  const res = await fetch(`${s.url}/module.js`);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("cache-control"), "no-store");
  assert.match(String(res.headers.get("content-type")), /^text\/javascript/);
  assert.equal(await res.text(), "export const answer = 42;\n");
});

test("a directory serves its index.html", async (t) => {
  const s = await fixture();
  t.after(() => s.close());
  const res = await fetch(`${s.url}/dir/`);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("cache-control"), "no-store");
  assert.match(String(res.headers.get("content-type")), /^text\/html/);
  assert.match(await res.text(), /<title>index<\/title>/);
});

test("a missing file and an empty folder are 404, still no-store", async (t) => {
  const s = await fixture();
  t.after(() => s.close());
  for (const path of ["/missing.js", "/empty/"]) {
    const res = await fetch(`${s.url}${path}`);
    assert.equal(res.status, 404, path);
    assert.equal(res.headers.get("cache-control"), "no-store", path);
  }
});

test("a percent-encoded climb cannot leave the served root", async (t) => {
  const s = await fixture();
  t.after(() => s.close());
  // the file exists one level up; the encoded separator decodes after the URL parser's dot-segment pass, so only
  // the server's own check stops it
  const outside = `${basename(s.root)}-outside.txt`;
  const res = await fetch(`${s.url}/..%2f${outside}`);
  assert.equal(res.status, 404);
  assert.equal(res.headers.get("cache-control"), "no-store");
});

test("a method other than GET or HEAD is refused", async (t) => {
  const s = await fixture();
  t.after(() => s.close());
  const res = await fetch(`${s.url}/module.js`, { method: "POST" });
  assert.equal(res.status, 405);
  assert.equal(res.headers.get("cache-control"), "no-store");
});

test("HEAD sends the headers and no body", async (t) => {
  const s = await fixture();
  t.after(() => s.close());
  const res = await fetch(`${s.url}/module.js`, { method: "HEAD" });
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("cache-control"), "no-store");
  assert.equal(await res.text(), "");
});

test("a link to a file or a folder outside the root is 404; a link that stays inside still serves (vKaD6X)", async (t) => {
  const s = await fixture();
  t.after(() => s.close());
  const outside = join(s.root, "..", `${basename(s.root)}-outside.txt`);
  const outsideDir = join(s.root, "..", `${basename(s.root)}-outside-dir`);
  mkdirSync(outsideDir);
  writeFileSync(join(outsideDir, "index.html"), "<title>outside</title>\n");
  writeFileSync(join(outsideDir, "secret.txt"), "secret\n");
  symlinkSync(outside, join(s.root, "link-file.txt"));
  symlinkSync(outsideDir, join(s.root, "link-dir"));
  symlinkSync(join(s.root, "module.js"), join(s.root, "link-inside.js"));
  for (const path of ["/link-file.txt", "/link-dir/", "/link-dir/secret.txt", "/link-dir/index.html"]) {
    const res = await fetch(`${s.url}${path}`, { redirect: "manual" });
    assert.equal(res.status, 404, path);
    assert.equal(res.headers.get("cache-control"), "no-store", path);
  }
  const inside = await fetch(`${s.url}/link-inside.js`);
  assert.equal(inside.status, 200);
  assert.equal(await inside.text(), "export const answer = 42;\n");
});

test("a directory asked for without its trailing slash is redirected to the slashed URL, query kept", async (t) => {
  const s = await fixture();
  t.after(() => s.close());
  const res = await fetch(`${s.url}/dir?x=1&y=2`, { redirect: "manual" });
  assert.equal(res.status, 301);
  assert.equal(res.headers.get("location"), "/dir/?x=1&y=2");
  assert.equal(res.headers.get("cache-control"), "no-store");
  const bare = await fetch(`${s.url}/dir`, { redirect: "manual" });
  assert.equal(bare.headers.get("location"), "/dir/");
  // the slashed URL, a file, and a missing path still answer as before
  assert.equal((await fetch(`${s.url}/dir/`)).status, 200);
  assert.equal((await fetch(`${s.url}/module.js`, { redirect: "manual" })).status, 200);
  assert.equal((await fetch(`${s.url}/missing`, { redirect: "manual" })).status, 404);
});

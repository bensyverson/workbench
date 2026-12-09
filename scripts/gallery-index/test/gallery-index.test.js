// The gallery's index page: one card per manifest entry, each linking to that entry's own artifact.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, existsSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { renderIndex, checkEntries } from "../lib.js";

const build = join(dirname(fileURLToPath(import.meta.url)), "../build.js");

/** @param {Record<string, string>} [over] */
const entry = (over = {}) => ({ name: "a-b", title: "A <b>", about: 'It says "hi" & more.', path: "examples/a", artifact: "https://claude.ai/artifact/AAAA", ...over });

test("the index has a card per entry: title, about and a link to its artifact, all escaped, with its picture", () => {
  const html = renderIndex("The gallery", [entry(), entry({ name: "c", title: "C", artifact: "https://claude.ai/artifact/CCCC" })]);
  assert.match(html, /<title>The gallery<\/title>/);
  assert.equal((html.match(/<article/g) ?? []).length, 2);
  assert.ok(html.includes('href="https://claude.ai/artifact/AAAA"') && html.includes('href="https://claude.ai/artifact/CCCC"'));
  assert.ok(html.includes("A &lt;b&gt;") && html.includes("It says &quot;hi&quot; &amp; more."));
  assert.ok(!html.includes("<b>"));
  assert.ok(html.includes('src="shots/a-b.png"'));
  assert.ok(html.includes('target="_blank"') && html.includes('rel="noopener"'));
});

test("the index meets the artifact host's page rules: a viewport meta and a claude:search summary naming each entry", () => {
  const html = renderIndex("The gallery", [entry(), entry({ name: "c", title: "C", artifact: "https://claude.ai/artifact/CCCC" })]);
  assert.match(html, /<meta name="viewport" content="width=device-width, initial-scale=1">/);
  const search = html.match(/<meta name="claude:search" content="([^"]*)">/);
  assert.ok(search, "a claude:search meta");
  assert.ok(search[1].includes("A &lt;b&gt;") && search[1].includes("C"), search[1]);
  assert.ok(search[1].length < 600, `${search[1].length} characters`);
});

test("checkEntries refuses an entry with no artifact URL, a URL that is not https, and a repeated or odd name", () => {
  assert.doesNotThrow(() => checkEntries([entry()]));
  assert.throws(() => checkEntries([entry({ artifact: "" })]), /a-b.*artifact/);
  assert.throws(() => checkEntries([entry({ artifact: "javascript:alert(1)" })]), /https/);
  assert.throws(() => checkEntries([entry(), entry()]), /twice/);
  assert.throws(() => checkEntries([entry({ name: "../x" })]), /name/);
  assert.throws(() => checkEntries([]), /empty/);
});

test("build.js writes index.html and copies each entry's shot, and refuses a manifest with a missing artifact", () => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "gallery-index-")));
  const shots = join(root, "shots");
  mkdirSync(shots);
  writeFileSync(join(shots, "a-b.png"), "PNG");
  const manifest = join(root, "gallery.json");
  writeFileSync(manifest, JSON.stringify([entry()]));
  const out = join(root, "out");
  const ok = spawnSync("node", [build, manifest, out, "--title", "Gallery"], { encoding: "utf8" });
  assert.equal(ok.status, 0, ok.stderr);
  assert.match(readFileSync(join(out, "index.html"), "utf8"), /artifact\/AAAA/);
  assert.equal(readFileSync(join(out, "shots/a-b.png"), "utf8"), "PNG");

  writeFileSync(manifest, JSON.stringify([entry({ artifact: "" })]));
  const bad = spawnSync("node", [build, manifest, join(root, "out2")], { encoding: "utf8" });
  assert.equal(bad.status, 1);
  assert.match(bad.stderr, /artifact/);
  assert.ok(!existsSync(join(root, "out2/index.html")));

  writeFileSync(manifest, JSON.stringify([entry({ name: "no-shot" })]));
  const noShot = spawnSync("node", [build, manifest, join(root, "out3")], { encoding: "utf8" });
  assert.equal(noShot.status, 1);
  assert.match(noShot.stderr, /no-shot\.png/);
});

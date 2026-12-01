import test from "node:test";
import assert from "node:assert/strict";
import { forbiddenIn, mutateStem, pageOffersActions, reportOf, withoutNumbers } from "../checker/scan.js";

test("forbiddenIn finds the network and Node, by line, and leaves comments and the SVG namespace", () => {
  const text = [
    "// fetch(url) is only a comment",
    'const a = fetch("x");',
    'import fs from "node:fs";',
    'const svg = `<svg xmlns="http://www.w3.org/2000/svg">`;',
    'const u = "https://example.org/font";',
    "const b = Buffer.from([]);",
  ].join("\n");
  assert.deepEqual(forbiddenIn(text).map((h) => [h.line, h.what]), [[2, "fetch"], [3, "a node: import"], [5, "a URL"], [6, "Buffer"]]);
});

test("mutateStem scales a number after a stem name or a stem call, and nothing else", () => {
  const text = '.metrics({ stem: 80, xHeight: 500 }).glyph("l").stemWidth(60).stem({ x: 70 }).extra({ stemmed: 10 })';
  const r = mutateStem(text, 1.5);
  assert.equal(r.count, 3);
  assert.equal(r.text, '.metrics({ stem: 120, xHeight: 500 }).glyph("l").stemWidth(90).stem({ x: 70 }).extra({ stemmed: 15 })');
  assert.equal(mutateStem("no such name: 3", 2).count, 0);
});

test("withoutNumbers makes two texts that differ in a literal equal, and keeps any other difference", () => {
  assert.equal(withoutNumbers("a: 84, b: 0.6"), withoutNumbers("a: 124, b: 0.65"));
  assert.notEqual(withoutNumbers("a: 84"), withoutNumbers("b: 84"));
});

test("reportOf lists the sections a report lacks, and the bullets under Kit gaps", () => {
  const ok = "# R\n## 1. What I built\nx\n## Where the documents misled me\n## What I had to guess\n## Kit gaps\n- one thing\n* another\ntext\n## Difficulty\n3\n";
  assert.deepEqual(reportOf(ok), { missing: [], gaps: ["one thing", "another"] });
  assert.deepEqual(reportOf("## What I built\n").missing, ["Where the documents misled me", "What I had to guess", "Kit gaps", "Difficulty"]);
});

// A tripwire, not a requirement: the page's host does not call runAction today (grep kit/page/host and kit/core,
// 2026-12-01), which is kit gap KG01. When this test fails, the page offers actions: delete KG01 from checker/codes.js,
// and read the first legs' reports again.
test("the page does not offer actions yet (the kit gap KG01 is open)", async () => {
  assert.equal(await pageOffersActions(), false);
});

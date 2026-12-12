// The text capability's pieces without a browser or a wb binary: the corpus, the Bench file, the answer parser, the page, the
// analysis. The real thing is prerelease/text.prerelease.js.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import vm from "node:vm";
import { describe, failures, rows, slackByClass, slackLines } from "../analyze.js";
import { benchFile, findWb, literalSafe, parseWidths } from "../bound.js";
import { classes, corpus, family, usable } from "../corpus.js";
import { KNOWN } from "../known.js";
import { panelFace, textPage } from "../page.js";

test("the corpus covers every class the brief names", () => {
  const have = new Set(classes(usable()).map(family));
  for (const want of ["ascii", "ascii-widest", "ascii-narrowest", "latin-1", "greek", "cyrillic", "combining", "cjk", "hangul", "emoji", "box-drawing", "arrows"]) assert.ok(have.has(want), `${want} in ${[...have]}`);
});

test("every usable string can be a Bench literal, once, and the corpus is a few thousand strings", () => {
  const all = usable();
  assert.ok(all.every((s) => literalSafe(s.text)));
  assert.equal(new Set(all.map((s) => s.text)).size, all.length);
  assert.ok(all.length > 1000 && all.length < 10000, String(all.length));
  assert.ok(corpus().length >= all.length);
});

test("the corpus holds the widest and narrowest ASCII runs and the ZWJ and flag emoji the brief names", () => {
  const texts = new Set(usable().map((s) => s.text));
  assert.ok(texts.has("W".repeat(120)) && texts.has("i".repeat(120)));
  assert.ok([...texts].some((t) => t.includes("‍")), "a ZWJ sequence");
  assert.ok([...texts].some((t) => /\p{Regional_Indicator}{2}/u.test(t)), "a flag");
  assert.ok([...texts].some((t) => /\p{M}/u.test(t)), "a combining mark");
});

test("every KNOWN family is a family of the corpus", () => {
  const have = new Set(classes(usable()).map(family));
  for (const name of KNOWN.keys()) assert.ok(have.has(name), name);
});

test("literalSafe refuses a quote, a brace, a backslash, a control and edge spaces", () => {
  for (const bad of ['a"b', "a{b", "a}b", "a\\b", "a\nb", " a", "a ", ""]) assert.equal(literalSafe(bad), false, JSON.stringify(bad));
  for (const ok of ["a b", "日本", "😀", "é"]) assert.equal(literalSafe(ok), true);
});

test("benchFile writes one sample per string and refuses a string a literal cannot hold", () => {
  const text = benchFile(["ab", "日本"]);
  assert.match(text, /preview s0\(\) -> \(State, P\) \{\n {4}return \(State\(s: "ab"\), P\(\)\)/);
  assert.match(text, /preview s1\(\)[^]*State\(s: "日本"\)/);
  assert.throws(() => benchFile(['a"b']), /Bench literal/);
});

/** @param {Record<string, string[] | string>} byName */
const answer = (byName) => JSON.stringify({ ok: true, states: Object.entries(byName).map(([name, lines]) => ({ name, lines: ["col 0,0 4000x15", ...(Array.isArray(lines) ? lines : [lines])] })) });

test("parseWidths reads each sample's text box in sample order, whatever order the states came back in", () => {
  const json = answer({ s1: '  text 0,0 70x15 "bb"', s0: '  text 0,0 35x15 "a"' });
  assert.deepEqual(parseWidths(json, 2), [35, 70]);
});

test("parseWidths refuses a wrapped text, a missing box, a missing sample, a failed preview and a stranger", () => {
  assert.throws(() => parseWidths(answer({ s0: '  text 0,0 4000x30 "wrapped"' }), 1), /wrapped/);
  assert.throws(() => parseWidths(answer({ s0: "  nothing" }), 1), /no text box/);
  assert.throws(() => parseWidths(answer({ s0: '  text 0,0 1x15 "a"' }), 2), /no answer for sample s1/);
  assert.throws(() => parseWidths(JSON.stringify({ ok: false }), 1), /not ok/);
  assert.throws(() => parseWidths(answer({ other: '  text 0,0 1x15 "a"' }), 1), /not one of ours/);
});

test("findWb honors WB_BIN, then this checkout's release build, then the main checkout's", () => {
  const root = mkdtempSync(join(tmpdir(), "text-findwb-"));
  const main = mkdtempSync(join(tmpdir(), "text-findwb-main-"));
  assert.equal(findWb({ env: {}, root, mainRoot: () => null }), null);
  mkdirSync(join(main, "target/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), "");
  assert.equal(findWb({ env: {}, root, mainRoot: () => main }), join(main, "target/release/wb"));
  mkdirSync(join(root, "target/debug"), { recursive: true });
  writeFileSync(join(root, "target/debug/wb"), "");
  assert.equal(findWb({ env: {}, root, mainRoot: () => main }), join(root, "target/debug/wb"));
  assert.equal(findWb({ env: { WB_BIN: join(main, "target/release/wb") }, root, mainRoot: () => null }), join(main, "target/release/wb"));
  assert.equal(findWb({ env: { WB_BIN: join(main, "nope") }, root, mainRoot: () => main }), null);
});

test("panelFace reads the core's face and holds it to the bound's size", () => {
  const { face, size } = panelFace();
  assert.equal(size, 11);
  assert.match(face, /^400 11px .*monospace$/);
});

test("the text page is valid script that carries the real measure.js, the corpus and the face", () => {
  const html = textPage(["a", "日本"], "400 11px ui-monospace, monospace");
  const scripts = [...html.matchAll(/<script>([^]*?)<\/script>/g)].map((m) => m[1]);
  assert.ok(scripts.length > 0);
  for (const s of scripts) assert.doesNotThrow(() => new vm.Script(`(async () => {${s}})`));
  assert.ok(html.includes("function createMeasure"), "web/measure.js is in the page");
  assert.ok(html.includes('["a","日本"]') && html.includes("400 11px ui-monospace, monospace"));
});

const samples = [
  { cls: "ascii-text", text: "ab" },
  { cls: "ascii-each", text: "W" },
  { cls: "emoji", text: "😀" },
];

test("failures are exactly the strings wider than their bound, with a hair of float tolerance", () => {
  const all = rows(samples, [14, 7, 16], [13.6, 7.0004, 17]);
  assert.deepEqual(failures(all).map((r) => r.text), ["😀"]);
  assert.throws(() => rows(samples, [1], [1, 2, 3]), /3 strings, 1 bounds/);
});

test("describe names the string, class, code points, engine, face and both widths", () => {
  const [r] = failures(rows([samples[2]], [16], [17]));
  const line = describe(r, "sleepy", "ui-monospace");
  for (const part of ['"😀"', "emoji", "U+1F600", "sleepy", "ui-monospace", "17 px", "16 px", "1 px too narrow"]) assert.ok(line.includes(part), `${part} in ${line}`);
});

test("slack per class family groups the -each, -text and -run kinds and keeps the worst, median and ratio", () => {
  const table = slackByClass(rows(samples, [14, 7, 16], [13, 7, 17]));
  const ascii = table.find((c) => c.family === "ascii");
  assert.deepEqual({ n: ascii?.n, failed: ascii?.failed, worst: ascii?.worst }, { n: 2, failed: 0, worst: 0 });
  assert.equal(table.find((c) => c.family === "emoji")?.failed, 1);
  assert.equal(table.find((c) => c.family === "emoji")?.ratio, 17 / 16);
  const lines = slackLines(table);
  assert.match(lines[0], /class/);
  assert.equal(lines.length, 3);
});

test("the planted too-narrow bound (every bound shrunk) fails the strings the real bound passes", () => {
  const real = rows(samples, [14, 7, 16], [13, 6.9, 15]);
  assert.equal(failures(real).length, 0);
  const planted = rows(samples, [14, 7, 16].map((w) => w * 0.5), [13, 6.9, 15]);
  assert.equal(failures(planted).length, 3);
});

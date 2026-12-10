// Tests for the host draft's checker: its rules (HD01 to HD10), its capability set and its
// desugaring into today's Bench. None runs `wb`; check.sh's runs on reference/ cover that.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { mask } from './lib/scan.mjs';
import { checkRules, capabilities } from './lib/rules.mjs';
import { desugar } from './lib/desugar.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const ref = join(here, 'reference');

/** @param {string} name */
function load(name) {
  return { path: join(ref, name), src: readFileSync(join(ref, name), 'utf8') };
}

/** @param {string} src @param {string} [path] */
function codes(src, path = join(ref, 'probe.bench')) {
  return checkRules(path, src).map((f) => f.code).sort();
}

test('mask blanks comments and string text, keeps length and newlines', () => {
  const src = 'let a = "x // {b} y" // persist\nlet c = 1';
  const m = mask(src);
  assert.equal(m.length, src.length);
  assert.equal(m.split('\n').length, 2);
  assert.ok(!m.includes('persist'));
  assert.ok(m.includes('{b}'), 'an interpolation stays code');
  assert.ok(m.includes('let c = 1'));
});

test('the known-good sample breaks no rule', () => {
  const { path, src } = load('good.bench');
  assert.deepEqual(checkRules(path, src), []);
});

test('the known-bad sample breaks every rule it marks', () => {
  const { path, src } = load('bad.bench');
  assert.deepEqual(
    [...new Set(codes(src, path))],
    ['HD01', 'HD02', 'HD03', 'HD04', 'HD05', 'HD06', 'HD07', 'HD09', 'HD10'],
  );
});

test('the capability set is found by use', () => {
  const { src } = load('good.bench');
  assert.deepEqual(capabilities(src), [
    'host.date', 'host.file.pick', 'host.file.save', 'host.image', 'host.store', 'host.text',
  ]);
  assert.deepEqual(capabilities('bench 1\nfn f() -> int { return 1 }\n'), []);
});

/** The good sample with one edit, which must break exactly `code`. */
const mutations = [
  ['HD01', 'record Seen { day', 'record Seen { persist day'],
  ['HD02', 'persist names: [String] = []', 'persist names: [File] = []'],
  ['HD03', 'persist names:', 'persist out names:'],
  ['HD04', 'w: WallTime,', 'w: WallTime, w2: WallTime,'],
  ['HD04', 'w: WallTime,', 'w: inout WallTime,'],
  ['HD05', 'files: [File max 4]', 'files: [String max 4]'],
  ['HD05', 'multiple: true)', 'multiple: true, shows: (st) => st.last)'],
  ['HD06', 'drop: drop(files)', 'drop: drop(nothing)'],
  ['HD06', 'on: pick(files)', 'on: drop(files)'],
  ['HD07', ', saved: [Saved max 4]', ''],
  ['HD08', 'decoded: [Decoded max 4]', 'decoded: [Decoded max 4], back: [Save max 1]'],
  ['HD09', 'st.head = f.blob.window(0, 8)', 'st.head = Blob(size: 0, hash: "").window(0, 8)'],
  ['HD10', '"header.bin"', '"missing.bin"'],
  ['HD10', 'file header: Bytes', 'file header: Blob'],
];

for (const [code, from, to] of mutations) {
  test(`${code}: ${to.trim() || 'removing ' + from.trim()}`, () => {
    const { path, src } = load('good.bench');
    assert.ok(src.includes(from), `the sample holds ${from}`);
    assert.deepEqual(codes(src.replace(from, to), path), [code]);
  });
}

test('a rule in a comment or a string is not a use', () => {
  const { path, src } = load('good.bench');
  const commented = src.replace('pub let sample', '// persist x: Blob = Blob(size: 0)\npub let sample');
  assert.deepEqual(checkRules(path, commented), []);
});

test('desugar keeps every line where it was', () => {
  const { src } = load('good.bench');
  const { text } = desugar(src, { host: 'host-stub/host.bench', plus: 'host-stub/plus.bench' });
  assert.equal(text.split('\n').length, src.split('\n').length + 1, 'one line added, after the edition line');
  const lines = text.split('\n');
  assert.equal(lines[0], 'bench 1');
  assert.match(lines[1], /^use "host-stub\/plus\.bench" \{ .*u32le.*\}$/);
  assert.match(lines[1], /\bimage\b/);
  assert.match(lines[1], /\bbytesCount\b/);
  assert.match(lines[1], /\bsetU16le\b/);
});

test('desugar writes the draft in today\'s Bench', () => {
  const { src } = load('good.bench');
  const { text } = desugar(src, { host: 'host-stub/host.bench', plus: 'host-stub/plus.bench' });
  assert.ok(text.includes('use "host-stub/host.bench" {'));
  assert.ok(!/\bi64\b/.test(text), 'i64 becomes f64');
  assert.ok(!/\bpersist\b/.test(text));
  assert.ok(text.includes('control files = .record'));
  assert.ok(!text.includes('pick('));
  assert.ok(!text.includes('drop('));
  assert.ok(text.includes('setU16le(&st.head, 0, 7)'));
  assert.ok(text.includes('bytesCount( 8)'));
  assert.ok(text.includes('let header: Bytes = bytesCount(0)'));
  assert.match(text, /use view \{ Node, View, el, text\s*\}/);
});

test('desugar removes a gesture and the comma that went with it', () => {
  const src = 'bench 1\nlet a = el(.div, .(on: pick(f), key: "k"), [])\nlet b = el(.div, .(key: "k", drop: drop(f)), [])\n';
  const { text } = desugar(src, { host: 'h.bench', plus: 'p.bench' });
  const lines = text.split('\n');
  assert.match(lines[2], /\.\(\s*key: "k"\s*\)/);
  assert.match(lines[3], /\.\(key: "k"\s*\)/);
});

test('desugar leaves a Program the draft does not touch as it was, but for the added line', () => {
  const src = 'bench 1\nfn f(x: int) -> int { return x + 1 }\n';
  const { text } = desugar(src, { host: 'h.bench', plus: 'p.bench' });
  assert.equal(text, 'bench 1\n\nfn f(x: int) -> int { return x + 1 }\n');
});

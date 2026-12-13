// Re-blesses crates/wb-panel/tests/golden/panel.json by hand-driven rule: only the cases the Rust panel now answers
// differently change, and each must hold a character the text bound counts by a rule that moved (emoji or
// pictograph, fallback glyph, loose mark). A changed case with none is a real regression: the script stops.
//
//   node scripts/parity/rebless-panel-golden.mjs [--write]
//
// Without --write it prints the table and touches nothing. The golden stays a frozen fixture: run this only with a
// written reason (the README's Traps), and read the diff.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const goldenPath = join(root, 'crates/wb-panel/tests/golden/panel.json');
const text = readFileSync(goldenPath, 'utf8');
const cases = JSON.parse(text);
const format = (value) => JSON.stringify(value, null, 1) + (text.endsWith('\n') ? '\n' : '');
if (format(cases) !== text) throw new Error('panel.json does not round-trip at indent 1; the script would rewrite its formatting');

const out = join(mkdtempSync(join(tmpdir(), 'rebless-')), 'answers.json');
const run = spawnSync('cargo', ['test', '-p', 'wb-panel', '--test', 'it', 'writes_panel_answers_for_rebless', '--', '--ignored'], {
  cwd: root,
  env: { ...process.env, WB_REBLESS_OUT: out },
  stdio: 'inherit',
});
if (run.status !== 0) throw new Error('the Rust helper failed');
const answers = JSON.parse(readFileSync(out, 'utf8'));
if (answers.length !== cases.length) throw new Error('case count differs');

/** Sets `to` into `from`'s shape: the golden's key order, the new values. */
const inOrder = (from, to) => {
  if (Array.isArray(to) && Array.isArray(from)) return to.map((v, i) => (i < from.length ? inOrder(from[i], v) : v));
  if (to && typeof to === 'object' && from && typeof from === 'object') {
    const made = {};
    for (const key of Object.keys(from)) if (key in to) made[key] = inOrder(from[key], to[key]);
    for (const key of Object.keys(to)) if (!(key in made)) made[key] = to[key];
    return made;
  }
  return to;
};
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** Every string in a value. */
const strings = (v, into = []) => {
  if (typeof v === 'string') into.push(v);
  else if (v && typeof v === 'object') for (const x of Object.values(v)) strings(x, into);
  return into;
};
// The fallback ranges are read from the bound itself, so this guard cannot drift from it.
const measure = readFileSync(join(root, 'crates/wb-panel/src/measure.rs'), 'utf8');
const fallback = [...measure.match(/FALLBACK_GLYPHS[^=]*=\s*&\[([^\]]*)\]/)[1].matchAll(/\(0x([0-9a-f]+),\s*0x([0-9a-f]+)\)/g)].map(
  (m) => [parseInt(m[1], 16), parseInt(m[2], 16)],
);
if (fallback.length < 10) throw new Error('could not read FALLBACK_GLYPHS from measure.rs');
const classOf = (ch) => {
  const cp = ch.codePointAt(0);
  if (/^\p{Extended_Pictographic}$/u.test(ch)) return 'emoji/pictograph';
  if (/^[\p{M}\u{1F3FB}-\u{1F3FF}‍️]$/u.test(ch)) return 'loose mark';
  if (fallback.some(([lo, hi]) => cp >= lo && cp <= hi)) return 'fallback glyph';
  return null;
};
/** The characters of a case's text whose width a moved rule decides; plain accents and CJK are not among them. */
const suspects = (input) => {
  const found = new Map();
  // The input is a JavaScript literal (NaN and Infinity occur), so it is scanned as text, \u escapes decoded.
  const raw = input.input.replace(/\\u([0-9a-fA-F]{4})/g, (_, h) => String.fromCharCode(parseInt(h, 16)));
  for (const ch of raw) {
    const kind = classOf(ch);
    if (kind) found.set(ch, kind);
  }
  return found;
};

const firstDiff = (a, b, at = '') => {
  if (a && b && typeof a === 'object' && typeof b === 'object') {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const d = firstDiff(a[k], b[k], `${at}.${k}`);
      if (d) return d;
    }
    return null;
  }
  return a === b ? null : { at, old: a, now: b };
};

const rows = [];
const changed = [];
cases.forEach((c, i) => {
  const a = answers[i];
  if (a.name !== c.name) throw new Error(`case ${i}: ${a.name} is not ${c.name}`);
  if (a.throws !== c.throws) throw new Error(`${c.name}: throws changed; a real regression`);
  if (a.throws) return;
  const now = { ...c };
  for (const key of ['cell', 'diagnostics', 'problems']) now[key] = a[key];
  if (a.root) now.root = a.root;
  else now.rootSha256 = a.rootSha256;
  now.report = { ...c.report, clean: a.clean };
  if (a.lines) now.report.lines = a.lines;
  else now.report.linesSha256 = a.linesSha256;
  if (firstDiff(c, now) === null) return;
  const kinds = suspects(c);
  if (kinds.size === 0) throw new Error(`${c.name}: changed but its text has no character the bound counts by a moved rule; a real regression`);
  const d = firstDiff(c, now) ?? { at: '', old: '', now: '' };
  const shown = (v) => (typeof v === 'string' && v.length > 40 ? `${v.slice(0, 14)}...` : v);
  rows.push(`| ${c.name} | ${[...new Set(kinds.values())].join(', ')} | ${d.at} | ${shown(d.old)} | ${shown(d.now)} |`);
  changed.push(i);
  cases[i] = inOrder(c, now);
});

console.log('| case | character class | first change | old | new |\n|---|---|---|---|---|');
console.log(rows.join('\n'));
console.log(`${changed.length} of ${cases.length} cases change`);
if (process.argv.includes('--write')) writeFileSync(goldenPath, format(cases));

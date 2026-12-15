// Writes the `text` package's case tables (`bench/packages/text/`) from V8, and checks they are
// current. Usage: node scripts/text-tables/generate.mjs [--check] [--out <dir>] [--quiet]
//
// The three tables and what they hold, each maximal runs of one constant delta, `[from, delta,
// len]` sorted by `from`, a code point outside every run mapping to itself:
//
// - `LOWER_RUNS` and `UPPER_RUNS`, the simple case mappings. "Simple" is V8's own:
//   `toLowerCase`/`toUpperCase` where the result is exactly one code point; where V8 gives more
//   than one code point (`İ` gives "i" + U+0307, `ß` upper-cases to "SS"), the code point maps to
//   itself.
// - `FOLD_RUNS`, the caseless fold, which V8 gives no function for. Two code points are
//   case-equivalent when V8's caseless (`iu`) matching equates them: the classes of that matcher,
//   derived here by narrowing the classes the one-code-point `toLowerCase`/`toUpperCase` mappings
//   suggest (a superset: the matcher does not equate ı with I, though `toUpperCase(ı)` is "I")
//   with the matcher itself over every candidate pair. `fold` maps a code point to the smallest in
//   its class, so equal folds mean case-equivalent strings and a class's member is one lookup.
//
// Every code point is checked against V8's own caseless matcher before anything is written: the
// class member matches every class member (over all code points), and on every pair of
// case-active code points V8's matcher agrees with the fold exactly. A mismatch stops the run.
//
// Rerun after a Node upgrade; `--check` compares the files against a fresh computation without
// writing (exit 1 when stale). scripts/text-tables/README.md records the sizes and what they cost.
import { existsSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const PKG = join(HERE, "..", "..", "bench", "packages", "text");

const FIRST = 0;
const LAST = 0x10ffff;
const isSurrogate = (/** @type {number} */ cp) => cp >= 0xd800 && cp <= 0xdfff;

/** V8's case mapping restricted to one code point: the code point itself when V8 gives none or several. */
export function simpleMap(/** @type {number} */ cp, /** @type {"lower" | "upper"} */ which) {
  const s = String.fromCodePoint(cp)[which === "lower" ? "toLowerCase" : "toUpperCase"]();
  if ([...s].length === 1) return s.codePointAt(0);
  return cp;
}

/** The code points every check and the file headers' examples speak of, beyond the case-active ones. */
const NAMED = [
  0x41, 0x61, 0x49, 0x69, 0x130, 0x131, 0xDF, 0x1E9E, 0x3A3, 0x3C2, 0x3C3, 0x390, 0x3B0, 0x17F,
  0x73, 0x53, 0xFB00, 0xFB01, 0xFB02, 0xFB03, 0xFB04, 0xFB05, 0xFB06, 0x149, 0x2BC, 0x1C4, 0x1C5,
  0x1C6, 0x212A, 0x212B, 0x2126, 0x1D400, 0x1D401, 0x1D41A, 0x1F88, 0x1F80, 0xA7B0, 0x345, 0x1E9B,
];

/** Escapes a one-code-point string for a RegExp source under the `u` flag. */
export function escapeSource(/** @type {string} */ s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * The tables from V8, over `from` to `to` (inclusive; surrogates skipped).
 * @returns {{
 *   lower: number[], upper: number[], fold: number[],
 *   lowerRuns: [number, number, number][], upperRuns: [number, number, number][],
 *   foldRuns: [number, number, number][],
 *   active: number[], problems: string[],
 * }}
 */
export function compute(/** @type {number} */ from = FIRST, /** @type {number} */ to = LAST) {
  /** @type {number[]} */
  const lower = [];
  /** @type {number[]} */
  const upper = [];
  /** @type {number[]} */
  const fold = [];
  for (let cp = from; cp <= to; cp++) {
    if (isSurrogate(cp)) continue;
    lower[cp] = simpleMap(cp, "lower");
    upper[cp] = simpleMap(cp, "upper");
  }
  // Case-equivalence classes. The one-code-point case mappings suggest supersets of the
  // matcher's classes (V8's matcher does not equate ı with I, though toUpperCase(ı) is "I"), so
  // the candidates are unioned first, then narrowed by the matcher over each candidate class.
  /** @type {number[]} */
  const parent = [];
  for (let cp = from; cp <= to; cp++) parent[cp] = cp;
  /** @type {(x: number) => number} */
  const find = (/** @type {number} */ x) => {
    while (parent[x] !== x) {
      parent[x] = parent[parent[x]];
      x = parent[x];
    }
    return x;
  };
  const union = (/** @type {number} */ a, /** @type {number} */ b) => {
    const ra = find(a);
    const rb = find(b);
    if (ra !== rb) parent[rb] = ra;
  };
  for (let cp = from; cp <= to; cp++) {
    if (isSurrogate(cp)) continue;
    const s = String.fromCodePoint(cp);
    const lo = s.toLowerCase();
    const up = s.toUpperCase();
    if ([...lo].length === 1) union(cp, lo.codePointAt(0));
    if ([...up].length === 1) union(cp, up.codePointAt(0));
  }
  // Code points V8 maps to the same result — however long — are candidates too: the matcher
  // equates ﬅ with ﬆ (both toUpperCase to "ST") though neither's one-code-point mapping links them.
  /** @type {Map<string, number>} */
  const sameResult = new Map();
  for (let cp = from; cp <= to; cp++) {
    if (isSurrogate(cp)) continue;
    const s = String.fromCodePoint(cp);
    for (const t of [s.toLowerCase(), s.toUpperCase()]) {
      const first = sameResult.get(t);
      if (first === undefined) sameResult.set(t, cp);
      else union(first, cp);
    }
  }
  /** The candidate classes: root to its members. */
  /** @type {Map<number, number[]>} */
  const candidates = new Map();
  for (let cp = from; cp <= to; cp++) {
    if (isSurrogate(cp)) continue;
    const root = find(cp);
    const list = candidates.get(root);
    if (list === undefined) candidates.set(root, [cp]);
    else list.push(cp);
  }
  // Narrow each candidate class with V8's matcher: members it equates stay together.
  /** @type {Map<number, RegExp>} */
  const matchers = new Map();
  const matcherFor = (/** @type {number} */ cp) => {
    let re = matchers.get(cp);
    if (re === undefined) {
      re = new RegExp(escapeSource(String.fromCodePoint(cp)), "iu");
      matchers.set(cp, re);
    }
    return re;
  };
  /** @type {Map<number, number>} */
  const members = new Map();
  for (const list of candidates.values()) {
    if (list.length === 1) {
      members.set(list[0], list[0]);
      continue;
    }
    /** @type {number[]} */
    const narrow = list.map(() => -1);
    let group = 0;
    for (let i = 0; i < list.length; i++) {
      if (narrow[i] >= 0) continue;
      narrow[i] = group;
      for (let j = i + 1; j < list.length; j++) {
        if (narrow[j] < 0 && matcherFor(list[i]).test(String.fromCodePoint(list[j]))) narrow[j] = group;
      }
      group++;
    }
    // Each group's smallest member is the class's member.
    /** @type {Map<number, number>} */
    const smallest = new Map();
    for (let i = 0; i < list.length; i++) {
      const cur = smallest.get(narrow[i]);
      if (cur === undefined || list[i] < cur) smallest.set(narrow[i], list[i]);
    }
    for (let i = 0; i < list.length; i++) {
      members.set(list[i], smallest.get(narrow[i]));
    }
  }
  // The fold maps each code point to its class's member.
  for (let cp = from; cp <= to; cp++) {
    if (isSurrogate(cp)) continue;
    fold[cp] = members.get(cp);
  }
  // The case-active code points: any mapping moves them, or the fold does.
  /** @type {number[]} */
  const active = [];
  for (let cp = from; cp <= to; cp++) {
    if (isSurrogate(cp)) continue;
    if (lower[cp] !== cp || upper[cp] !== cp || fold[cp] !== cp) active.push(cp);
  }
  for (const cp of NAMED) {
    if (cp >= from && cp <= to && !isSurrogate(cp) && !active.includes(cp)) active.push(cp);
  }
  active.sort((a, b) => a - b);
  return {
    lower,
    upper,
    fold,
    lowerRuns: runsOf(lower, from, to),
    upperRuns: runsOf(upper, from, to),
    foldRuns: runsOf(fold, from, to),
    active,
    problems: [],
  };
}

/** The maximal runs of one constant non-zero delta as `[from, delta, len]`, sorted by `from`. */
export function runsOf(/** @type {number[]} */ map, /** @type {number} */ from, /** @type {number} */ to) {
  /** @type {[number, number, number][]} */
  const runs = [];
  let start = -1;
  let delta = 0;
  const flush = (/** @type {number} */ end) => {
    if (start >= 0 && delta !== 0) runs.push([start, delta, end - start + 1]);
    start = -1;
  };
  for (let cp = from; cp <= to; cp++) {
    if (isSurrogate(cp)) {
      flush(cp - 1);
      continue;
    }
    const d = map[cp] - cp;
    if (d === 0) {
      flush(cp - 1);
      continue;
    }
    if (start >= 0 && d === delta) continue;
    flush(cp - 1);
    start = cp;
    delta = d;
  }
  flush(to);
  return runs;
}

/** Checks the tables against V8's own caseless matcher; the problems found, empty when they hold. */
export function verify(/** @type {ReturnType<typeof compute>} */ t) {
  /** @type {string[]} */
  const problems = [];
  const hex = (/** @type {number} */ n) => "U+" + n.toString(16).toUpperCase().padStart(4, "0");
  // The class member matches every code point it folds (over all of them, not only the active).
  for (let cp = 0; cp <= LAST; cp++) {
    if (isSurrogate(cp)) continue;
    if (t.fold[cp] === cp) continue;
    const re = new RegExp(escapeSource(String.fromCodePoint(t.fold[cp])), "iu");
    if (!re.test(String.fromCodePoint(cp))) {
      problems.push(`${hex(cp)}: V8's matcher does not match its fold ${hex(t.fold[cp])}`);
      if (problems.length > 20) return problems;
    }
  }
  // On every pair of case-active code points, V8's matcher agrees with the fold exactly.
  /** @type {Map<number, RegExp>} */
  const res = new Map();
  for (const a of t.active) {
    const re = new RegExp(escapeSource(String.fromCodePoint(a)), "iu");
    res.set(a, re);
    for (const b of t.active) {
      if (re.test(String.fromCodePoint(b)) !== (t.fold[a] === t.fold[b])) {
        problems.push(
          `${hex(a)} vs ${hex(b)}: matcher ${re.test(String.fromCodePoint(b))}, fold equal ${t.fold[a] === t.fold[b]}`,
        );
        if (problems.length > 20) return problems;
      }
    }
  }
  // The encodings decode back to the maps.
  for (let cp = 0; cp <= LAST; cp++) {
    if (isSurrogate(cp)) continue;
    if (runAt(t.lowerRuns, cp) !== t.lower[cp]) problems.push(`LOWER_RUNS misses ${hex(cp)}`);
    if (runAt(t.upperRuns, cp) !== t.upper[cp]) problems.push(`UPPER_RUNS misses ${hex(cp)}`);
    if (runAt(t.foldRuns, cp) !== t.fold[cp]) problems.push(`FOLD_RUNS misses ${hex(cp)}`);
    if (problems.length > 20) return problems;
  }
  return problems;
}

/** The mapped code point of `cp` under `[from, delta, len]` runs: `cp` outside every run. */
export function runAt(/** @type {[number, number, number][]} */ runs, /** @type {number} */ cp) {
  let lo = 0;
  let hi = runs.length - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const [from, delta, len] = runs[mid];
    if (cp < from) hi = mid - 1;
    else if (cp >= from + len) lo = mid + 1;
    else return cp + delta;
  }
  return cp;
}

const versions = () =>
  `// generated by scripts/text-tables/generate.mjs from V8 ${process.versions.v8} (node ${process.versions.node}, ICU ${process.versions.icu}), Unicode ${process.versions.unicode}: do not edit.`;

/** One table file's text: the header, then the constant. */
function tableFile(/** @type {string} */ header, /** @type {string} */ name, /** @type {string} */ type, /** @type {[number, number, number][] | [number, number][]} */ rows, /** @type {(r: any) => string} */ fmt) {
  const lines = ["bench 1", header, ""];
  lines.push(`pub let ${name}: ${type} = [`);
  for (const r of rows) lines.push(`  ${fmt(r)},`);
  lines.push("]", "");
  return lines.join("\n");
}

const LOWER_HEADER = [
  versions(),
  "// Regenerate: node scripts/text-tables/generate.mjs    check: node scripts/text-tables/generate.mjs --check",
  "//",
  "// The simple lowercase mapping as maximal runs of one constant delta: [from, delta, len], sorted by",
  "// `from`, each run mapping `from` to `from + len - 1` by `from + delta`; a code point outside every",
  "// run maps to itself. Simple is V8's own: toLowerCase where it gives one code point, the code point",
  "// itself where it gives more (U+0130 to 'i' + U+0307, U+00DF to 'SS' upper): see README.md.",
].join("\n");

const UPPER_HEADER = [
  versions(),
  "// Regenerate: node scripts/text-tables/generate.mjs    check: node scripts/text-tables/generate.mjs --check",
  "//",
  "// The simple uppercase mapping as maximal runs of one constant delta: [from, delta, len], sorted by",
  "// `from`, each run mapping `from` to `from + len - 1` by `from + delta`; a code point outside every",
  "// run maps to itself. Simple is V8's own: toUpperCase where it gives one code point, the code point",
  "// itself where it gives more (U+00DF to 'SS'): see README.md.",
].join("\n");

const FOLD_HEADER = [
  versions(),
  "// Regenerate: node scripts/text-tables/generate.mjs    check: node scripts/text-tables/generate.mjs --check",
  "//",
  "// The caseless fold as maximal runs of one constant delta: [from, delta, len], sorted by",
  "// `from`, each run mapping `from` to `from + len - 1` by `from + delta`; a code point outside",
  "// every run folds to itself. Two code points share a fold when V8's caseless (iu) matching equates",
  "// them; the fold of each class is its smallest code point, so equal folds mean case-equivalent code",
  "// points. The classes and the check are in generate.mjs and its README.",
].join("\n");

/** The three files' texts, keyed by path. */
export function tableTexts(/** @type {ReturnType<typeof compute>} */ t) {
  return {
    "lower-table.bench": tableFile(LOWER_HEADER, "LOWER_RUNS", "[[int]]", t.lowerRuns, ([f, d, l]) => `[${f}, ${d}, ${l}]`),
    "upper-table.bench": tableFile(UPPER_HEADER, "UPPER_RUNS", "[[int]]", t.upperRuns, ([f, d, l]) => `[${f}, ${d}, ${l}]`),
    "fold-table.bench": tableFile(FOLD_HEADER, "FOLD_RUNS", "[[int]]", t.foldRuns, ([f, d, l]) => `[${f}, ${d}, ${l}]`),
  };
}

function main() {
  const args = process.argv.slice(2);
  const check = args.includes("--check");
  const quiet = args.includes("--quiet");
  const outIdx = args.indexOf("--out");
  const out = outIdx >= 0 && args[outIdx + 1] ? args[outIdx + 1] : PKG;
  const t = compute();
  const problems = verify(t);
  if (problems.length > 0) {
    console.error("the tables do not agree with V8:");
    for (const p of problems) console.error("  " + p);
    process.exit(1);
  }
  const texts = tableTexts(t);
  const say = (/** @type {string} */ s) => {
    if (!quiet) console.log(s);
  };
  say(`runs: lower ${t.lowerRuns.length}, upper ${t.upperRuns.length}, fold ${t.foldRuns.length}; case-active code points ${t.active.length}`);
  if (check) {
    let stale = false;
    for (const [name, text] of Object.entries(texts)) {
      const path = join(out, name);
      const now = existsSync(path) && readFileSync(path, "utf8") === text;
      if (!now) stale = true;
      say(`${now ? "current" : "STALE"}  ${name}`);
    }
    process.exit(stale ? 1 : 0);
  }
  mkdirSync(out, { recursive: true });
  for (const [name, text] of Object.entries(texts)) {
    writeFileSync(join(out, name), text);
    say(`wrote ${join(out, name)}`);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();

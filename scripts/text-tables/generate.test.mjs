import { test } from "node:test";
import assert from "node:assert/strict";
import { simpleMap, escapeSource, compute, runsOf, runAt } from "./generate.mjs";

// The generator's fast parts: the mapping rules, the run encoding's round trip, and the fold's
// invariants over small ranges that hold the code points the package's docs speak of. The full
// sweep and the current-or-stale answer are `generate.mjs --check` (scripts/text-tables/
// README.md); this file must stay under a second.

const hex = (/** @type {number} */ n) => "U+" + n.toString(16).toUpperCase().padStart(4, "0");

/** The code points the docs and tests name, each in a range of its own so `compute` stays small. */
const RANGES = [
  [0x41, 0x7a], // A..z: the plain mappings, both cases in the range
  [0x128, 0x140], // İ (U+0130) and ı (U+0131)
  [0x170, 0x180], // ſ (U+017F)
  [0x390, 0x3c5], // the Greek sigma class and the accented vowels
  [0x1e98, 0x1ea2], // ẞ (U+1E9E)
  [0x2120, 0x2130], // the kelvin sign (U+212A) and angstrom (U+212B)
  [0xfb00, 0xfb08], // the ligatures ff, fi, fl, ffi, ffI, st, st
];

test("simpleMap takes V8's mapping only where it is one code point", () => {
  assert.equal(simpleMap(0x41, "lower"), 0x61); // A -> a
  assert.equal(simpleMap(0x61, "upper"), 0x41); // a -> A
  assert.equal(simpleMap(0x130, "lower"), 0x130); // İ: toLowerCase gives i + U+0307, so it stays
  assert.equal(simpleMap(0xdf, "upper"), 0xdf); // ß: toUpperCase gives "SS", so it stays
  assert.equal(simpleMap(0x1e9e, "upper"), 0x1e9e); // ẞ: toUpperCase gives itself
  assert.equal(simpleMap(0x17f, "upper"), 0x53); // ſ -> S
  assert.equal(simpleMap(0x17f, "lower"), 0x17f); // ſ stays
  assert.equal(simpleMap(0x212a, "upper"), 0x212a); // the kelvin sign is already upper
  assert.equal(simpleMap(0x212a, "lower"), 0x6b); // and lowercases to k
  assert.equal(simpleMap(0x3a3, "lower"), 0x3c3); // Σ -> σ (the simple mapping, not the final ς)
  assert.equal(simpleMap(0x3c2, "lower"), 0x3c2); // ς stays ς
});

test("escapeSource escapes a RegExp source's specials", () => {
  assert.equal(escapeSource("a.b*c"), "a\\.b\\*c");
  assert.equal(escapeSource("(a|b)"), "\\(a\\|b\\)");
  assert.equal(escapeSource("a+b?c"), "a\\+b\\?c");
  assert.equal(escapeSource(String.fromCodePoint(0x3b2)), String.fromCodePoint(0x3b2)); // no specials
});

test("runsOf and runAt round-trip a synthetic map", () => {
  // A map with runs of one delta and holes between: 10..20 is +2, 50 is -1, the rest identity.
  const from = 0;
  const to = 100;
  const map = [];
  for (let cp = from; cp <= to; cp++) map[cp] = cp;
  for (let cp = 10; cp <= 20; cp++) map[cp] = cp + 2;
  map[50] = 49;
  const runs = runsOf(map, from, to);
  assert.deepEqual(runs, [[10, 2, 11], [50, -1, 1]]);
  for (let cp = from; cp <= to; cp++) {
    assert.equal(runAt(runs, cp), map[cp], hex(cp));
  }
  // An identity map has no runs.
  assert.deepEqual(runsOf(Array.from({ length: to - from + 1 }, (_, i) => from + i), from, to), []);
});

test("compute is deterministic over a range", () => {
  const a = compute(0x41, 0x61);
  const b = compute(0x41, 0x61);
  assert.deepEqual(a.lowerRuns, b.lowerRuns);
  assert.deepEqual(a.upperRuns, b.upperRuns);
  assert.deepEqual(a.foldRuns, b.foldRuns);
  assert.deepEqual(a.active, b.active);
});

test("the runs round-trip every code point of each range", () => {
  for (const [from, to] of RANGES) {
    const t = compute(from, to);
    for (let cp = from; cp <= to; cp++) {
      if (cp >= 0xd800 && cp <= 0xdfff) continue;
      assert.equal(runAt(t.lowerRuns, cp), t.lower[cp], `lower ${hex(cp)}`);
      assert.equal(runAt(t.upperRuns, cp), t.upper[cp], `upper ${hex(cp)}`);
      assert.equal(runAt(t.foldRuns, cp), t.fold[cp], `fold ${hex(cp)}`);
    }
  }
});

test("the fold's invariant holds except at U+0131, and matches V8's matcher", () => {
  for (const [from, to] of RANGES) {
    const t = compute(from, to);
    for (const cp of t.active) {
      if (cp === 0x131) continue; // ı: upper(ı) is "I", but I is not in ı's class
      // A small range is not closed under the mappings: the invariant is asserted where the
      // mapped code point is in the range too (the ASCII and Turkish ranges are closed).
      if (t.fold[t.lower[cp]] !== undefined) {
        assert.equal(t.fold[t.lower[cp]], t.fold[cp], `fold(lower(${hex(cp)}))`);
      }
      if (t.fold[t.upper[cp]] !== undefined) {
        assert.equal(t.fold[t.upper[cp]], t.fold[cp], `fold(upper(${hex(cp)}))`);
      }
    }
    // V8's caseless matcher agrees with the fold on every pair of the range's active code points.
    const re = new Map();
    for (const a of t.active) re.set(a, new RegExp(escapeSource(String.fromCodePoint(t.fold[a])), "iu"));
    for (const a of t.active) {
      for (const b of t.active) {
        assert.equal(
          re.get(a).test(String.fromCodePoint(b)),
          t.fold[a] === t.fold[b],
          `${hex(a)} vs ${hex(b)}`,
        );
      }
    }
  }
});

test("the named code points fold as the package's docs say", () => {
  const t = compute(0x390, 0x3c5);
  // The sigma class: σ, ς and Σ all fold to Σ (U+03A3, the smallest).
  assert.equal(t.fold[0x3c3], 0x3a3);
  assert.equal(t.fold[0x3c2], 0x3a3);
  assert.equal(t.fold[0x3a3], 0x3a3);
  const turkish = compute(0x130, 0x131);
  assert.equal(turkish.fold[0x130], 0x130); // İ folds to itself
  assert.equal(turkish.fold[0x131], 0x131); // ı folds to itself
  const ligatures = compute(0xfb00, 0xfb06);
  assert.equal(ligatures.fold[0xfb05], 0xfb05); // ﬅ and ﬆ share a class; ﬅ is the smallest
  assert.equal(ligatures.fold[0xfb06], 0xfb05);
  const longS = compute(0x53, 0x17f); // S in the range, so ſ's class reaches it
  assert.equal(longS.fold[0x17f], 0x53); // ſ folds to S, s's class
  assert.equal(longS.fold[0x73], 0x53); // s folds to S
});

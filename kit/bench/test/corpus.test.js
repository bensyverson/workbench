// @ts-nocheck: these tests probe a dynamic tree and print it; the code under test is checked.
// The trial legs' Bench files as a corpus: code blind agents wrote against the
// drafts, which nobody wrote this parser for. Each file parses, or each failure
// is listed below by file and line with its reason.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { parseBench } from "../parser.js";
import { nodes } from "./helpers.js";

const LEGS = new URL("../../../scripts/bench-lang-trial/legs/", import.meta.url);

const FILES = [
  "round3/bench-haiku/calc.bench", "round3/bench-sonnet/calc.bench",
  "round4/bench-haiku/calc.bench", "round4/bench-sonnet/calc.bench",
  "round5/bench-haiku/peg.bench", "round5/bench-sonnet/peg.bench",
  "round6/optics-haiku/optics.bench", "round6/optics-sonnet/optics.bench",
  "round7/optics-haiku/optics.bench", "round7/optics-sonnet/optics.bench",
];

/**
 * Expected failures: "<file>:<line>" to the reason it is not a bug in the parser.
 * A reason is a line the leg marked GUESS, or a form the spec changed after that round.
 * @type {Record<string, string>}
 */
const EXPECTED = {
  // The match's arms end in commas (lines 101 to 112): [settle.lex-arms] separates arms by newlines.
  "round3/bench-haiku/calc.bench:101": "form changed after round 3: match arms were comma-separated",
  // `fail` is a reserved word now ([settle.keywords]); the leg declared a function named `fail`.
  "round3/bench-sonnet/calc.bench:33": "form changed after round 3: `fail` is reserved, a leg's function name",
  // `0..<<pairs`: a typo in the leg, not a form of any draft.
  "round4/bench-haiku/calc.bench:99": "leg typo: `..<<`",
  // `{ inside = true; break }`: the leg wrote semicolons although every draft says there are none ([lines.statements]).
  "round5/bench-sonnet/peg.bench:165": "leg broke the no-semicolons rule in a one-line block",
  "round5/bench-sonnet/peg.bench:172": "leg broke the no-semicolons rule in a one-line block",
  "round5/bench-sonnet/peg.bench:282": "leg broke the no-semicolons rule in a one-line block",
  "round5/bench-sonnet/peg.bench:303": "leg broke the no-semicolons rule in a one-line block",
  "round5/bench-sonnet/peg.bench:308": "leg broke the no-semicolons rule in a one-line block",
  "round5/bench-sonnet/peg.bench:364": "leg broke the no-semicolons rule in a one-line block",
};

test("every core leg file parses, or its failures are listed with a reason", () => {
  const unexpected = [];
  const seen = new Set();
  for (const f of FILES) {
    const r = parseBench(readFileSync(new URL(f, LEGS), "utf8"));
    assert.ok(r.tree.decls.length >= 10, `${f} parsed to ${r.tree.decls.length} declarations`);
    for (const n of nodes(r.tree)) assert.ok(n.range[0] <= n.range[1] && n.loc.start.line >= 1, `${f}: ${n.type} has a bad span`);
    for (const d of r.diagnostics) {
      const key = `${f}:${d.loc.start.line}`;
      if (Object.hasOwn(EXPECTED, key)) { seen.add(key); continue; }
      unexpected.push(`${key} ${d.code} ${d.message}`);
    }
  }
  assert.deepEqual(unexpected, []);
  assert.deepEqual(Object.keys(EXPECTED).filter((k) => !seen.has(k)), [], "an expected failure no longer happens: delete it from the list");
});

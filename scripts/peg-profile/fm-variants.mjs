// Writes source variants of scripts/interp-speed/fm.bench that each do by hand what a candidate pass
// or lowering change would do, so timing each against the base prices that change before it is built
// (leaf zLuoKO). Every variant returns the same `Out` as the base, to the last digit.
//
//   node scripts/peg-profile/fm-variants.mjs <out dir>
//
// base: fm.bench unchanged.
// P:    `ops[k].level` reads one field: the levels are a list of their own, so the item read loads one
//       f64 instead of the whole six-field `Op` (what projecting a field out of a list item would do).
// R:    each list item is read once and written once in the inner loop's turn update
//       (`let t = turns[k] + step[k]; turns[k] = t - floor(t)`), so the repeated bounds checks and
//       uniqueness tests of `turns` go (what common-subexpression elimination of item reads would do).
// E:    `stepEnv(&envs[k])` goes through a local copy, so the call no longer zeroes the item's six
//       slots in memory before it and checks the index and uniqueness twice (what not zeroing a moved-out
//       scalar would do, roughly).
// PRE:  all three.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const out = process.argv[2];
if (!out) throw new Error("usage: node scripts/peg-profile/fm-variants.mjs <out dir>");
mkdirSync(out, { recursive: true });

const base = readFileSync(join(root, "scripts/interp-speed/fm.bench"), "utf8");
const rep = (s, a, b) => {
  if (!s.includes(a)) throw new Error(`fm.bench no longer holds: ${a}`);
  return s.replace(a, b);
};
const P = (s) =>
  rep(
    rep(
      rep(s, "  var outs: [f64] = []\n", "  var outs: [f64] = []\n  var levels: [f64] = []\n"),
      "    outs.push(0)\n",
      "    outs.push(0)\n    levels.push(o.level)\n",
    ),
    "* ops[k].level *",
    "* levels[k] *",
  );
const R = (s) => rep(s, "      turns[k] += step[k]\n      turns[k] -= floor(turns[k])\n", "      let t = turns[k] + step[k]\n      turns[k] = t - floor(t)\n");
const E = (s) =>
  rep(
    s,
    "      let y = stepEnv(&envs[k]) *",
    "      var env = envs[k]\n      let lv = stepEnv(&env)\n      envs[k] = env\n      let y = lv *",
  );

// N: no `sin`: the operator's phase times 0.1 stands in for its sine, in fm-N.bench and in fm-N.js
// (scripts/interp-speed/fm.js with the same change), so the two time everything but the sine.
const NOSIN = "(TWO_PI * turns[k] + md) * 0.1";
const N = (s) => rep(s, "sin(TWO_PI * turns[k] + md)", NOSIN);

// NL: N with the samples counted instead of kept (`samples.push(mix)` and `samples.count` become a
// counter), so N against NL prices the per-sample push (its uniqueness test, growth and cell charge).
const L = (s) =>
  rep(rep(rep(s, "  var samples: [f64] = []\n", "  var kept = 0\n"), "    samples.push(mix)\n", "    kept += 1\n"), "count: samples.count", "count: kept");

const variants = { base, P: P(base), R: R(base), E: E(base), PRE: E(R(P(base))), N: N(base), NL: L(N(base)) };
for (const [k, v] of Object.entries(variants)) writeFileSync(join(out, `fm-${k}.bench`), v);
const js = readFileSync(join(root, "scripts/interp-speed/fm.js"), "utf8");
writeFileSync(join(out, "fm-N.js"), rep(js, "Math.sin(TWO_PI * turns[k] + md)", NOSIN));
console.log(`wrote ${Object.keys(variants).length} variants and fm-N.js to ${out}`);

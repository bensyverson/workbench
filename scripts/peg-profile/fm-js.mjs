// JavaScript's warm time a sample for scripts/interp-speed/fm.js and for a twin of it (fm-variants.mjs
// writes fm-N.js, the same voice without `sin`), as time.mjs times its JS row (the median of 9 warm
// calls of 2 s at 44.1 kHz), in interleaved rounds; then the twin's result, to compare with the Bench
// variant's (leaf zLuoKO). See README.md.
//
//   node scripts/peg-profile/fm-js.mjs <fm-N.js> [rounds]

import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { voice as base } from "../interp-speed/fm.js";

const [twinPath, roundsArg] = process.argv.slice(2);
if (!twinPath) throw new Error("usage: node scripts/peg-profile/fm-js.mjs <fm-N.js> [rounds]");
const { voice: twin } = await import(pathToFileURL(resolve(twinPath)).href);
const SECONDS = 2;
const RATE = 44100;
const N = SECONDS * RATE;

/** @param {(hz: number, seconds: number, sr: number) => unknown} f */
const time = (f) => {
  const xs = [];
  for (let i = 0; i < 9; i++) {
    const t0 = process.hrtime.bigint();
    f(220, SECONDS, RATE);
    xs.push(Number(process.hrtime.bigint() - t0) / N);
  }
  xs.sort((a, b) => a - b);
  return xs[4];
};
base(220, SECONDS, RATE);
twin(220, SECONDS, RATE);
for (let r = 0; r < Number(roundsArg ?? 4); r++) {
  console.log(`round ${r + 1}: fm.js ${time(base).toFixed(1)} ns, twin ${time(twin).toFixed(1)} ns a sample`);
}
console.log(`twin result: ${JSON.stringify(twin(220, SECONDS, RATE))}`);

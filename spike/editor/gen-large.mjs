// Writes the 10,000-line file the page generates, for the native bench: node gen-large.mjs <optics.bench> <out>
import { readFileSync, writeFileSync } from "node:fs";
const generateLarge = new Function(readFileSync(new URL("./corpus.js", import.meta.url), "utf8") + "; return generateLarge;")();
const [, , inp, out] = process.argv;
writeFileSync(out, generateLarge(readFileSync(inp, "utf8"), 10000));

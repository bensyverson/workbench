#!/usr/bin/env node
// Which test files a change breaks, from two or more outputs of tests-by-file.js: a baseline, then one or more runs
// with a fault planted. A file that fails in any planted run is listed with its baseline test count, apart from the
// test files that retire whole (lists.js), and totaled by folder. README.md has the usage.

import { readFileSync, existsSync, statSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { WHOLE } from "./lists.js";

const [basePath, ...planted] = process.argv.slice(2);
if (!basePath || planted.length === 0 || basePath === "--help") {
  console.log("usage: node scripts/picture-path/broken.js <baseline.tsv> <planted.tsv> [<planted.tsv> …]\n  each file is the output of: node --import ./kit/test/verify-lowering.js --test --test-reporter=./scripts/picture-path/tests-by-file.js");
  process.exit(basePath === "--help" ? 0 : 2);
}

/** @param {string} path @returns {Map<string, { pass: number, fail: number }>} */
function rows(path) {
  if (!existsSync(path)) { console.error(`${path}: no such file`); process.exit(4); }
  const out = new Map();
  for (const line of readFileSync(path, "utf8").split("\n")) {
    const [pass, fail, file] = line.split("\t");
    if (file && !file.startsWith("(total")) out.set(file, { pass: Number(pass), fail: Number(fail) });
  }
  return out;
}
/** @param {string} p @returns {string[]} */
const walk = (p) => (!existsSync(p) ? [] : statSync(p).isFile() ? [p] : readdirSync(p).flatMap((n) => walk(join(p, n))));

const base = rows(basePath);
const failing = [...base].filter(([, r]) => r.fail > 0);
if (failing.length) { console.error(`the baseline has failing files (${failing.map(([f]) => f).join(", ")}): start from a green suite`); process.exit(4); }
const whole = new Set(Object.values(WHOLE).flatMap((g) => g.tests.flatMap(walk)));
const broken = new Set(planted.flatMap((p) => [...rows(p)].filter(([, r]) => r.fail > 0).map(([f]) => f)));

const count = (/** @type {string[]} */ fs) => fs.reduce((n, f) => n + (base.get(f)?.pass ?? 0), 0);
const gone = [...whole].filter((f) => base.has(f)).sort();
const other = [...broken].filter((f) => !whole.has(f)).sort();
console.log(`Retire whole: ${count(gone)} tests in ${gone.length} files (${gone.filter((f) => broken.has(f)).length} of them fail in a planted run)`);
console.log(`Break elsewhere: ${count(other)} tests in ${other.length} files`);
/** @type {Map<string, string[]>} */
const folders = new Map();
for (const f of other) { const k = f.split("/").slice(0, f.startsWith("kit/page/host/") ? 3 : 2).join("/"); folders.set(k, [...(folders.get(k) ?? []), f]); }
for (const [k, fs] of folders) console.log(`  ${k}: ${count(fs)} tests in ${fs.length} files`);
console.log("\nEach file (baseline tests)");
for (const f of other) console.log(`  ${base.get(f)?.pass ?? "?"}\t${f}`);

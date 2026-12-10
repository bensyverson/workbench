#!/usr/bin/env node
// Usage: node scripts/suite-times/suite-times.js [--top N] [--xml FILE] [--prerelease]
// Runs the fast suite (or, with --prerelease, the JS prerelease files) with the junit reporter and prints the slowest files
// (sum of test times) and the slowest single tests. With --xml FILE it reads
// an existing junit report instead of running. See README.md.
import { spawnSync } from "node:child_process";
import { readFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const args = process.argv.slice(2);
const flag = (/** @type {string} */ name, /** @type {string} */ dflt) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : dflt;
};
const top = Number(flag("--top", "25"));
let xml = flag("--xml", "");
if (!xml) {
  xml = join(mkdtempSync(join(tmpdir(), "suite-times-")), "junit.xml");
  // npm test's own file patterns, so this times exactly the fast suite; --prerelease times the prerelease files instead
  const script = JSON.parse(readFileSync("package.json", "utf8")).scripts.test;
  const patterns = args.includes("--prerelease")
    ? ["**/prerelease/*.prerelease.js"]
    : [...script.matchAll(/"([^"]+)"/g)].map((m) => m[1]);
  spawnSync(
    process.execPath,
    ["--test", "--test-reporter=junit", `--test-reporter-destination=${xml}`, ...patterns],
    { stdio: "ignore" },
  );
}
const text = readFileSync(xml, "utf8");
/** @type {Map<string, number>} */
const byFile = new Map();
/** @type {{ name: string, file: string, ms: number }[]} */
const tests = [];
for (const m of text.matchAll(/<testcase name="([^"]*)" time="([\d.]+)"[^>]*file="([^"]*)"/g)) {
  const ms = Number(m[2]) * 1000;
  const file = m[3].replace(process.cwd() + "/", "");
  byFile.set(file, (byFile.get(file) ?? 0) + ms);
  tests.push({ name: m[1], file, ms });
}
const fmt = (/** @type {number} */ ms) => ms.toFixed(0).padStart(7) + " ms";
const total = [...byFile.values()].reduce((a, b) => a + b, 0);
console.log(`${tests.length} tests in ${byFile.size} files, sum of test times ${(total / 1000).toFixed(1)} s`);
console.log("\nslowest files (sum of test times):");
for (const [f, ms] of [...byFile].sort((a, b) => b[1] - a[1]).slice(0, top)) console.log(fmt(ms), f);
console.log("\nslowest tests:");
for (const t of tests.sort((a, b) => b.ms - a.ms).slice(0, top)) console.log(fmt(t.ms), t.file, "::", t.name);

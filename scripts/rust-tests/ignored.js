// The prerelease run's filter. Cargo can run the `#[ignore]`d tests but cannot filter them by reason, so this reads the
// reasons from the sources: a test ignored for any reason but "prerelease" (a red probe filed for a finding, a
// measuring tool, a timing probe) is named to `--skip`, and what is left is the prerelease tests. See README.md.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** The reason a test is ignored for when it is a slow test of the prerelease suite. */
export const PRERELEASE = "prerelease";
/** The reason for a test only the release run (`WB_SWEEP=full`) runs: slow in every form. */
export const RELEASE = "release";

const HEAD = String.raw`#\[ignore(?:\s*=\s*"((?:[^"\\]|\\.)*)")?\s*\](?:\s*(?:#\[[^\n]*\]|//[^\n]*))*\s*(?:pub\s+)?(?:async\s+)?fn\s+`;
const IGNORED = new RegExp(`${HEAD}(\\w+)`, "g");
const MACRO_NAMED = new RegExp(`${HEAD}\\$`, "g");

/**
 * Each ignored test in a Rust source and its reason ("" for a bare `#[ignore]`), in source order. A test a macro names
 * (`fn $name`) is not found.
 * @param {string} source
 * @returns {{ name: string, reason: string }[]}
 */
export function ignoredTests(source) {
  return [...source.matchAll(IGNORED)].map((m) => ({ name: m[2], reason: m[1] ?? "" }));
}

/** @param {string} dir @returns {string[]} the `.rs` files under it, skipping build output */
function rustFiles(dir) {
  /** @type {string[]} */
  const out = [];
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.name === "target" || e.name === "node_modules") continue;
    const path = join(dir, e.name);
    if (e.isDirectory()) out.push(...rustFiles(path));
    else if (e.name.endsWith(".rs")) out.push(path);
  }
  return out;
}

/**
 * The names to pass `--skip` so that `--ignored` runs only the prerelease tests, and how many tests that leaves (the
 * run must pass at least that many, or a test was dropped without a word). `--skip` matches substrings, so a skipped
 * name inside a prerelease test's name would silently drop that test: that is an error.
 * @param {string} root the repo root
 * @param {boolean} [release] the release run also keeps the tests ignored as "release"
 * @returns {{ skips: string[], expected: number }}
 */
export function ignoredPlan(root, release = false) {
  const runs = release ? [PRERELEASE, RELEASE] : [PRERELEASE];
  const all = rustFiles(join(root, "crates")).flatMap((f) => {
    const source = readFileSync(f, "utf8");
    const found = ignoredTests(source);
    // an ignore the reader cannot place (a macro-named test aside) would run by default, a red probe included
    const raw = (source.match(/#\[ignore\b/g) ?? []).length;
    const macros = [...source.matchAll(MACRO_NAMED)].length;
    if (raw !== found.length + macros) {
      throw new Error(`${f}: ${raw} ignore attributes but ${found.length} tests found (${macros} macro-named): teach ignored.js the shape`);
    }
    return found;
  });
  const skips = [...new Set(all.filter((t) => !runs.includes(t.reason)).map((t) => t.name))];
  const kept = all.filter((t) => runs.includes(t.reason)).map((t) => t.name);
  for (const skip of skips) {
    const hit = kept.find((k) => k.includes(skip));
    if (hit) throw new Error(`--skip ${skip} would also skip the prerelease test ${hit}: rename one`);
  }
  return { skips, expected: kept.length };
}

/**
 * The `--skip` names of {@link ignoredPlan}.
 * @param {string} root
 * @param {boolean} [release]
 * @returns {string[]}
 */
export function skipsFor(root, release = false) {
  return ignoredPlan(root, release).skips;
}

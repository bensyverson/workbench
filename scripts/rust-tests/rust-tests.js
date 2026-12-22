#!/usr/bin/env node
// Usage: node scripts/rust-tests/rust-tests.js [--jobs N] [--top N] [--prerelease] [-- <test binary args>]
// Builds the workspace's test binaries (cargo test --workspace --lib --bins --tests --no-run) and runs them all at
// once, each in its package's folder, as cargo test would run them one after another; then the tests named timed_*
// one binary at a time. With --prerelease, the same two phases over the tests ignored as "prerelease" only. With --
// args, one run of every binary at once with those args. See README.md.
import { spawn, spawnSync } from "node:child_process";
import { availableParallelism } from "node:os";
import { dirname, basename } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { ignoredPlan } from "./ignored.js";

const REPO = fileURLToPath(new URL("../..", import.meta.url));

/** @typedef {{ exe: string, dir: string, name: string }} Binary */
/** @typedef {{ passed: number, failed: number, ignored: number }} Counts */
/** `start` and `end` are epoch milliseconds: when the process was spawned and when it exited, so a test can say runs overlapped whatever the load. */
/** @typedef {{ bin: Binary, code: number, output: string, counts: Counts, seconds: number, start: number, end: number }} Result */

/**
 * The test executables in cargo's `--message-format=json` output, in its order.
 * @param {string} text
 * @returns {Binary[]}
 */
export function binariesOf(text) {
  /** @type {Binary[]} */
  const bins = [];
  for (const line of text.split("\n")) {
    if (!line.startsWith("{")) continue;
    const m = JSON.parse(line);
    if (m.reason !== "compiler-artifact" || !m.profile?.test || !m.executable) continue;
    const dir = dirname(m.manifest_path);
    bins.push({ exe: m.executable, dir, name: `${basename(dir)} ${m.target.name}` });
  }
  return bins;
}

/**
 * The sum of every `test result:` line in a binary's output.
 * @param {string} output
 * @returns {Counts}
 */
export function countsOf(output) {
  const counts = { passed: 0, failed: 0, ignored: 0 };
  for (const m of output.matchAll(/^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored/gm)) {
    counts.passed += Number(m[1]);
    counts.failed += Number(m[2]);
    counts.ignored += Number(m[3]);
  }
  return counts;
}

/** How long one binary may run before it is killed, in seconds: `WB_RUST_TEST_TIMEOUT_SECS`, else ten minutes. */
export const DEFAULT_TIMEOUT_SECONDS = 600;

/** @returns {number} */
function timeoutFromEnv() {
  const raw = process.env.WB_RUST_TEST_TIMEOUT_SECS;
  if (raw === undefined) return DEFAULT_TIMEOUT_SECONDS;
  const n = Number(raw);
  if (!Number.isFinite(n) || n <= 0) throw new Error(`WB_RUST_TEST_TIMEOUT_SECS=${raw}: not a positive number of seconds`);
  return n;
}

/**
 * Runs one binary in its folder, its stdout and stderr kept together. Past `timeoutSeconds` its whole process group
 * is killed (a test binary's own children go with it) and the result says `timed out: <name>`.
 * @param {Binary} bin
 * @param {string[]} args
 * @param {number} timeoutSeconds
 * @returns {Promise<Result>}
 */
function runOne(bin, args, timeoutSeconds) {
  const started = performance.now();
  const start = Date.now();
  return new Promise((resolve) => {
    let output = "";
    /** @param {number} code */
    const done = (code) =>
      resolve({
        bin,
        code,
        output,
        counts: countsOf(output),
        seconds: (performance.now() - started) / 1000,
        start,
        end: Date.now(),
      });
    const child = spawn(bin.exe, args, {
      cwd: bin.dir,
      env: { ...process.env, CARGO_MANIFEST_DIR: bin.dir },
      detached: true,
    });
    let timedOut = false;
    const timer = setTimeout(() => {
      timedOut = true;
      output += `timed out: ${bin.name} after ${timeoutSeconds} s (killed)\n`;
      try {
        if (child.pid !== undefined) process.kill(-child.pid, "SIGKILL");
      } catch {
        child.kill("SIGKILL");
      }
    }, timeoutSeconds * 1000);
    child.stdout.on("data", (d) => (output += d));
    child.stderr.on("data", (d) => (output += d));
    child.on("error", (e) => {
      clearTimeout(timer);
      output += `could not start ${bin.exe}: ${e.message}\n`;
      done(127);
    });
    // a binary killed by a signal has no code: a failure all the same
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      if (timedOut) return done(124);
      if (signal) output += `killed by ${signal}\n`;
      done(code ?? 128);
    });
  });
}

/**
 * Runs every binary, at most `jobs` at a time, and gives the results in the binaries' order.
 * @param {Binary[]} bins
 * @param {{ jobs: number, args: string[], timeoutSeconds?: number }} options
 * @returns {Promise<Result[]>}
 */
export async function runAll(bins, { jobs, args, timeoutSeconds = timeoutFromEnv() }) {
  /** @type {Result[]} */
  const results = new Array(bins.length);
  let next = 0;
  const worker = async () => {
    while (next < bins.length) {
      const i = next++;
      results[i] = await runOne(bins[i], args, timeoutSeconds);
    }
  };
  await Promise.all(Array.from({ length: Math.max(1, Math.min(jobs, bins.length)) }, worker));
  return results;
}

/** The binaries that take minutes in a prerelease run, longest first (`--top` prints them): one that starts last ends it. */
const LONG = ["wb-cli it", "bench-export it", "wb-core it"];

/**
 * The binaries with the long ones in front.
 * @param {Binary[]} bins
 * @returns {Binary[]}
 */
export function longestFirst(bins) {
  const rank = (/** @type {Binary} */ b) => (LONG.includes(b.name) ? LONG.indexOf(b.name) : LONG.length);
  return [...bins].sort((a, b) => rank(a) - rank(b));
}

/** The name prefix of a test that asserts on wall time: it runs only while no other binary does. */
export const TIMED = "timed_";

/**
 * The hook's run: every binary at once without its timed tests, then each binary's timed tests alone, so another
 * binary's load cannot skew a timing.
 * @param {Binary[]} bins
 * @param {number} jobs
 * @param {string[]} [extra] arguments for both phases (the prerelease run's `--ignored` and its skips)
 * @returns {Promise<Result[]>}
 */
export async function runPhased(bins, jobs, extra = []) {
  const rest = await runAll(bins, { jobs, args: ["-q", ...extra, "--skip", TIMED] });
  const timed = await runAll(bins, { jobs: 1, args: ["-q", ...extra, TIMED] });
  return [...rest, ...timed];
}

/**
 * What the run prints: each failing binary's output, then one summary line (and the failures' names).
 * @param {Result[]} results
 * @param {number} wall seconds
 * @param {number} top how many of the slowest binaries to name
 * @returns {{ ok: boolean, text: string }}
 */
export function summary(results, wall, top) {
  const failed = results.filter((r) => r.code !== 0);
  let text = "";
  for (const r of failed) text += `---- ${r.bin.name} (exit ${r.code}) ----\n${r.output}\n`;
  const sum = { passed: 0, failed: 0, ignored: 0 };
  for (const r of results) {
    sum.passed += r.counts.passed;
    sum.failed += r.counts.failed;
    sum.ignored += r.counts.ignored;
  }
  const slowest = [...results]
    .sort((a, b) => b.seconds - a.seconds)
    .slice(0, top)
    .map((r) => `${r.bin.name} ${r.seconds.toFixed(1)}s`)
    .join(", ");
  text +=
    `rust: ${new Set(results.map((r) => r.bin)).size} binaries, ${sum.passed} passed, ${sum.failed} failed, ${sum.ignored} ignored` +
    ` in ${wall.toFixed(1)}s; slowest: ${slowest}\n`;
  if (failed.length) text += `failed: ${failed.map((r) => r.bin.name).join(", ")}\n`;
  // a run that found no binary (cargo's output changed, say) tested nothing: not a pass
  if (results.length === 0) text += "rust-tests: no test binaries were found in cargo's build output\n";
  return { ok: failed.length === 0 && results.length > 0, text };
}

/**
 * The prerelease run's check that no test was dropped: fewer passes than tests the sources ignore as prerelease means
 * a skip or a filter took one out without a word.
 * @param {Result[]} results
 * @param {number} expected
 * @returns {string} the complaint, or "" when the count holds
 */
export function droppedTests(results, expected) {
  // a binary that failed or timed out took its tests with it: the failure is the report, not the count
  if (results.some((r) => r.code !== 0)) return "";
  const passed = results.reduce((n, r) => n + r.counts.passed, 0);
  return passed < expected ? `rust-tests: ${passed} tests passed but ${expected} are ignored as prerelease: a test was dropped\n` : "";
}

/** @param {string[]} argv */
async function main(argv) {
  const cut = argv.indexOf("--");
  const own = cut < 0 ? argv : argv.slice(0, cut);
  const args = cut < 0 ? null : argv.slice(cut + 1);
  /** @param {string} name @param {number} dflt */
  const num = (name, dflt) => {
    const i = own.indexOf(name);
    if (i < 0) return dflt;
    const n = Number(own[i + 1]);
    if (!Number.isInteger(n) || n < 1) {
      process.stderr.write(`rust-tests: ${name} takes a whole number of at least 1, got ${own[i + 1]}\n`);
      process.exit(2);
    }
    return n;
  };
  const jobs = num("--jobs", availableParallelism());
  const top = num("--top", 3);
  const build = spawnSync(
    "cargo",
    ["test", "--workspace", "--lib", "--bins", "--tests", "--no-run", "--quiet", "--message-format=json-render-diagnostics"],
    { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], maxBuffer: 64 * 1024 * 1024 },
  );
  if (build.status !== 0) {
    process.stderr.write("rust-tests: the test build failed (cargo's errors above)\n");
    process.exit(4);
  }
  const bins = binariesOf(build.stdout);
  const started = performance.now();
  const prerelease = own.includes("--prerelease") && !args;
  const plan = prerelease ? ignoredPlan(REPO, process.env.WB_SWEEP === "full") : null;
  const extra = plan ? ["--ignored", ...plan.skips.flatMap((n) => ["--skip", n])] : [];
  const results = args ? await runAll(bins, { jobs, args }) : await runPhased(plan ? longestFirst(bins) : bins, jobs, extra);
  const done = summary(results, (performance.now() - started) / 1000, top);
  const dropped = plan ? droppedTests(results, plan.expected) : "";
  const text = done.text + dropped;
  const ok = done.ok && !dropped;
  // not process.exit: straight after a write to a pipe it cuts the failing output at the pipe's buffer
  process.exitCode = ok ? 0 : 1;
  process.stdout.write(text);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) await main(process.argv.slice(2));

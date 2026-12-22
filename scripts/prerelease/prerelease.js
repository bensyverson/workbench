#!/usr/bin/env node
// Usage: node scripts/prerelease/prerelease.js [--release] [--only js|rust|doc]
// The prerelease suite: the JS prerelease files, the Rust tests ignored as "prerelease" and the doctests, all three at
// once. With --release, every sweep runs in full (WB_SWEEP=full); without, each sweep is its extremes plus a seeded
// sample (WB_SEED=<n> replays one). See README.md.
import { spawn } from "node:child_process";
import { setPriority } from "node:os";
import { pathToFileURL, fileURLToPath } from "node:url";

const REPO = fileURLToPath(new URL("../..", import.meta.url));

/** @typedef {{ name: string, cmd: string, args: string[] }} Job */
/** @typedef {{ job: Job, code: number, output: string, seconds: number }} Outcome */

/** The jobs of the suite, by name. */
export const JOBS = /** @type {Job[]} */ ([
  { name: "js", cmd: process.execPath, args: ["--test", "--test-timeout=600000", "**/prerelease/*.prerelease.js"] },
  { name: "rust", cmd: process.execPath, args: ["scripts/rust-tests/rust-tests.js", "--prerelease", "--jobs", "6"] },
  { name: "doc", cmd: "cargo", args: ["test", "--workspace", "--doc", "--no-fail-fast", "--quiet"] },
]);

/**
 * The jobs to run and the environment they share.
 * @param {{ release: boolean, only: string | null, env: Record<string, string | undefined> }} options
 * @returns {{ jobs: Job[], env: Record<string, string | undefined> }}
 */
export function plan({ release, only, env }) {
  const jobs = only ? JOBS.filter((j) => j.name === only) : JOBS;
  if (jobs.length === 0) throw new Error(`no such part: ${only} (js, rust or doc)`);
  const shared = { ...env };
  if (release) shared.WB_SWEEP = "full";
  else delete shared.WB_SWEEP;
  return { jobs, env: shared };
}

/** The niceness of every part: the suite fills the machine for minutes, and other work goes first. */
export const LOW_PRIORITY = 10;

/** How long one part may run before it is killed, in seconds: `WB_PRERELEASE_TIMEOUT_SECS`, else 25 minutes. */
export const DEFAULT_TIMEOUT_SECONDS = 1500;

/**
 * Runs the jobs at once and keeps each one's output. A part past `timeoutSeconds` is killed with its process group
 * and reported as `timed out: <name>` (exit 124).
 * @param {Job[]} jobs
 * @param {Record<string, string | undefined>} env
 * @param {string} cwd
 * @param {number} [timeoutSeconds]
 * @returns {Promise<Outcome[]>}
 */
export function runJobs(jobs, env, cwd, timeoutSeconds = Number(env.WB_PRERELEASE_TIMEOUT_SECS ?? DEFAULT_TIMEOUT_SECONDS)) {
  return Promise.all(
    jobs.map(
      (job) =>
        new Promise((resolve) => {
          const started = performance.now();
          let output = "";
          /** @param {number} code */
          const done = (code) => resolve({ job, code, output, seconds: (performance.now() - started) / 1000 });
          const child = spawn(job.cmd, job.args, { cwd, env, detached: true });
          try {
            // a child started later inherits it
            if (child.pid !== undefined) setPriority(child.pid, LOW_PRIORITY);
          } catch {
            // already ended: nothing to lower
          }
          let timedOut = false;
          const timer = setTimeout(() => {
            timedOut = true;
            output += `timed out: ${job.name} after ${timeoutSeconds} s (killed)\n`;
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
            output += `could not start ${job.cmd}: ${e.message}\n`;
            done(127);
          });
          child.on("close", (code, signal) => {
            clearTimeout(timer);
            if (timedOut) return done(124);
            if (signal) output += `killed by ${signal}\n`;
            done(code ?? 128);
          });
        }),
    ),
  );
}

/**
 * What the run prints: each failing job's output, then one line per job.
 * @param {Outcome[]} outcomes
 * @param {number} wall seconds
 * @returns {{ ok: boolean, text: string }}
 */
export function report(outcomes, wall) {
  let text = "";
  for (const o of outcomes.filter((o) => o.code !== 0)) text += `---- ${o.job.name} (exit ${o.code}) ----\n${o.output}\n`;
  for (const o of outcomes) text += `${o.job.name}: ${o.code === 0 ? "ok" : "FAILED"} in ${o.seconds.toFixed(1)}s\n`;
  const ok = outcomes.length > 0 && outcomes.every((o) => o.code === 0);
  text += `prerelease: ${ok ? "ok" : "FAILED"} in ${wall.toFixed(1)}s\n`;
  return { ok, text };
}

/**
 * Prints the report and ends the process with the verdict. `process.exit` straight after a write to a pipe cuts the
 * output at the pipe's buffer (64 KiB), and the failing part's output is what the report is for.
 * @param {string} text
 * @param {boolean} ok
 */
export function emit(text, ok) {
  process.exitCode = ok ? 0 : 1;
  process.stdout.write(text);
}

/** @param {string[]} argv */
async function main(argv) {
  const known = new Set(["--release", "--only"]);
  const bad = argv.filter((a, i) => a.startsWith("-") && !known.has(a) && argv[i - 1] !== "--only");
  if (bad.length) {
    process.stderr.write(`prerelease: unknown flag ${bad[0]}\n`);
    process.exit(2);
  }
  const at = argv.indexOf("--only");
  const only = at >= 0 ? (argv[at + 1] ?? "") : null;
  let chosen;
  try {
    chosen = plan({ release: argv.includes("--release"), only, env: process.env });
  } catch (e) {
    process.stderr.write(`prerelease: ${e instanceof Error ? e.message : e}\n`);
    process.exit(2);
  }
  const started = performance.now();
  const outcomes = await runJobs(chosen.jobs, chosen.env, REPO);
  const { ok, text } = report(outcomes, (performance.now() - started) / 1000);
  emit(text, ok);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) await main(process.argv.slice(2));

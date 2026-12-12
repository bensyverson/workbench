// The sleepy engine (headless WebKit with WebGL2): `sleepy query --selector` for the result and `sleepy console` for the console,
// each waiting for `<selector>[data-done]`. The page loads twice (one verb each), so a page must be repeatable. Never `sleepy
// eval`: it is refused in a worktree agent. Needs the sandbox off (README.md Traps).

import { execFile, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { materialize } from "./files.js";

/** @typedef {import("./types.js").PageSource} PageSource */
/** @typedef {import("./types.js").PageRun} PageRun */
/** @typedef {import("./types.js").RunOptions} RunOptions */
/** @typedef {import("./types.js").ConsoleLine} ConsoleLine */

const FALLBACK = "/opt/homebrew/bin/sleepy";

/**
 * Runs a program and gives its stdout; a failure carries the exit code and stderr.
 * @typedef {(file: string, args: string[], timeoutMs: number) => Promise<string>} Exec
 */
/** @type {Exec} */
const realExec = (file, args, timeoutMs) =>
  new Promise((resolve, reject) => {
    execFile(file, args, { encoding: "utf8", maxBuffer: 1 << 28, timeout: timeoutMs, killSignal: "SIGKILL" }, (err, stdout, stderr) => {
      if (!err) return resolve(stdout);
      const code = /** @type {{ code?: unknown, killed?: boolean }} */ (err);
      const how = code.killed ? `killed after ${timeoutMs} ms` : `exit ${code.code}`;
      reject(new Error(`${file} ${args[0]} failed (${how}): ${(stderr || stdout || String(err)).slice(0, 500)}. Inside the Bash sandbox sleepy's directory is unreadable: run with the sandbox off.`));
    });
  });

/**
 * The `sleepy` binary: the option, else `PATH`, else Homebrew's default. Null when none runs.
 * @param {string} [binary]
 * @returns {string | null}
 */
export function findSleepy(binary) {
  if (binary) return existsSync(binary) ? binary : null;
  const probe = spawnSync("sleepy", ["--version"], { encoding: "utf8" });
  if (!probe.error && probe.status === 0) return "sleepy";
  return existsSync(FALLBACK) ? FALLBACK : null;
}

/**
 * One console message of `sleepy console` as a line, or null for a level other than error and warn.
 * @param {{ level: string, text: string }} m
 * @returns {ConsoleLine | null}
 */
export function lineOf(m) {
  if (m.level === "error") return { level: "error", text: m.text };
  if (m.level === "warn" || m.level === "warning") return { level: "warning", text: m.text };
  return null;
}

/**
 * Loads the page in sleepy and reads the selector once the page marked it done.
 * @param {PageSource} page
 * @param {RunOptions} [options]
 * @param {Exec} [exec]
 * @returns {Promise<PageRun>}
 */
export async function runSleepy(page, options = {}, exec = realExec) {
  const selector = options.selector ?? "#result";
  const timeoutMs = options.timeoutMs ?? 30000;
  const binary = findSleepy(options.binary);
  if (!binary) throw new Error("`sleepy` is not installed (brew install bensyverson/tap/sleepy)");
  const file = materialize(page);
  try {
    const common = [file.url, "--wait-for", `${selector}[data-done]`, "--budget", String(timeoutMs), "--quiet"];
    if (options.size) common.push("--size", options.size);
    const [queried, logged] = await Promise.all([
      exec(binary, ["query", ...common, "--selector", selector], timeoutMs + 5000),
      exec(binary, ["console", ...common], timeoutMs + 5000),
    ]);
    const hits = JSON.parse(queried);
    if (!Array.isArray(hits) || hits.length === 0) throw new Error(`sleepy: ${selector} matched nothing`);
    const state = hits[0].attributes?.["data-done"];
    const messages = /** @type {{ level: string, text: string }[]} */ (JSON.parse(logged).messages ?? []);
    return {
      engine: "sleepy",
      text: String(hits[0].text ?? ""),
      failed: state === "error",
      console: messages.map(lineOf).filter((l) => l !== null),
    };
  } finally {
    file.cleanup();
  }
}

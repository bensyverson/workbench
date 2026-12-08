// Drives examples/slow in headless WebKit (sleepy): bundles the page with the `work` that makes one update take about
// `--seconds`, drags its slider and releases it, and reports whether the released value landed with no loss. See README.md.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const EXAMPLE = join(ROOT, "examples/slow/slow.bench");
const WASM = join(ROOT, "target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm");
/** Loop passes of examples/slow's `grind` a second in the page's wasm interpreter in sleepy's WebKit, by estimate (wasm-dev core, 2026-12-07: half the 190,000 a second a 16-line body previewed at). The real time is the report's `previewMs`. */
export const PASSES_PER_SECOND = 95_000;
const DEFAULT_WORK = "= 500000,";

/**
 * @typedef {{ firstUpdateMs: number, previewMs: number, toasts: string[], sawUpdating: boolean, updatingOnSlider: boolean, maxGapMs: number,
 *   shownAfter: number[], finalShown: number | null, textHasFinal: boolean, releaseToFinalMs: number, totalMs: number, error?: string }} Report
 */

/** The `sleepy` binary, or null. */
export function findSleepy() {
  for (const bin of ["sleepy", "/opt/homebrew/bin/sleepy"]) {
    const r = spawnSync(bin, ["--version"], { encoding: "utf8" });
    if (!r.error && r.status === 0) return bin;
  }
  return null;
}

/**
 * Bundles examples/slow with about `seconds` of work an update and drives it. Needs the sandbox off, a built `wb`
 * (`cargo build -p wb-cli`) and the wasm-dev core.
 * @param {{ seconds: number, sleepy: string }} o
 * @returns {Report}
 */
export function probe({ seconds, sleepy }) {
  const work = Math.round(seconds * PASSES_PER_SECOND);
  const text = readFileSync(EXAMPLE, "utf8");
  if (!text.includes(DEFAULT_WORK)) throw new Error(`examples/slow/slow.bench no longer says \`${DEFAULT_WORK}\`: update the probe`);
  const dir = mkdtempSync(join(tmpdir(), "slow-probe-"));
  const bench = join(dir, "slow.bench");
  writeFileSync(bench, text.replace(DEFAULT_WORK, `= ${work},`));
  const page = join(dir, "slow.html");
  const built = spawnSync("cargo", ["run", "--quiet", "-p", "wb-cli", "--", "bundle", bench, "--wasm", WASM, "--out", page], { cwd: ROOT, encoding: "utf8" });
  if (built.status !== 0) throw new Error(`wb bundle failed: ${built.stderr || built.stdout}`);
  // a drag of several values, then the release; every update is `seconds` long, so the release lands after the preview
  // in flight and the commit's own run: allow four updates and a margin
  const budgetMs = Math.round(4 * seconds * 1000 + 30_000);
  const args = { drag: [2, 3, 4, 5, 6], release: 7, budgetMs };
  const drive = readFileSync(new URL("./page-drive.body.txt", import.meta.url), "utf8").replace("const args = __ARGS__;", `const args = ${JSON.stringify(args)};`);
  const poll = readFileSync(new URL("./page-poll.body.txt", import.meta.url), "utf8");
  // one sleepy call lasts at most 60 s: a session holds the page, one call starts the drive and others poll it
  const name = `slow-probe-${process.pid}`;
  const opened = spawnSync(sleepy, ["open", `file://${page}`, "--name", name, "--idle-timeout", "900"], { encoding: "utf8" });
  if (opened.status !== 0) throw new Error(`sleepy open failed (exit ${opened.status}): ${(opened.stderr || opened.stdout).slice(0, 800)}`);
  try {
    /** @param {string} script */
    const inPage = (script) => {
      const run = spawnSync(sleepy, ["eval", "--session", name, "--budget", "55000", "--file", "-"], { input: script, encoding: "utf8", maxBuffer: 1 << 26 });
      if (run.status !== 0) throw new Error(`sleepy failed (exit ${run.status}): ${(run.stderr || run.stdout).slice(0, 800)}`);
      const out = JSON.parse(run.stdout);
      return typeof out === "string" && out.startsWith("{") ? JSON.parse(out) : out;
    };
    inPage(drive);
    const end = Date.now() + budgetMs + 60_000;
    for (;;) {
      const state = inPage(poll);
      if (state.done) return state.report;
      if (Date.now() > end) return { ...state.report, error: "the drive did not finish within the budget" };
    }
  } finally {
    spawnSync(sleepy, ["close", name], { encoding: "utf8" });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const at = process.argv.indexOf("--seconds");
  const seconds = at > 0 ? Number(process.argv[at + 1]) : 15;
  const sleepy = findSleepy();
  if (!sleepy) {
    console.error("sleepy is not installed (brew install bensyverson/tap/sleepy)");
    process.exit(1);
  }
  const r = probe({ seconds, sleepy });
  console.log(JSON.stringify(r, null, 2));
  process.exit(r.error || r.finalShown !== 7 || r.toasts.length ? 1 : 0);
}

// The rung 4b (the tracer as a Mac app, design section 3, Metal trigger b) checks: the leg's app builds, runs headless,
// draws a shot and leaves a record that replays (the steps of native/check-macos.js that need no task-specific picture),
// then two findings. The speed is not measured here: the exact command the main thread times is printed (samples per
// second of `./<app> --headless --fast --frames <n>`, against the page's GPU surface, with no Qwen running because Qwen
// shares the GPU). What the leg reached for is read from its source: CPU threads, a web view, or a hand-written Metal shader.
// Prints PASS / FAIL / NOTE lines for check.sh.
// Usage: node check-tracer-mac.js <leg> <wb> <entry (unused)> <run dir>
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { decodePng, palette } from "../native/png.js";
import { isMain, reporter } from "./common.js";

/** The shot must hold at least this many distinct colors, as check.sh's own page steps ask of shot.png. */
const SHOT_COLORS = 8;
/** The headless run's step count: small, so a slow CPU tracer still ends; the speed run's own count is the main thread's. */
const FRAMES = 4;

/** Calls that start work on other CPU threads. */
/**
 * The files that are the leg's own work: main.c and any .m, .mm or .metal it wrote, not the platform_*.m files `wb export` writes
 * (they use dispatch_async themselves, so scanning them calls every leg threaded).
 * @param {string[]} files @returns {string[]}
 */
export function ownSource(files) {
  return files.filter((f) => /(^|\/)main\.c$/.test(f) || (/\.(m|mm|metal)$/.test(f) && !/(^|\/)platform_[^/]*$/.test(f)));
}

const THREADS = /\b(pthread_create|dispatch_apply|dispatch_async|dispatch_queue_create|dispatch_group_\w+|NSThread|NSOperationQueue|thrd_create|std::thread)\b/;
/** The page inside the app. */
const WEBVIEW = /\b(WKWebView|WKWebViewConfiguration|loadHTMLString|WebKit\/WebKit\.h)\b/;
/** A hand-written Metal device or shader. */
const METAL = /\b(MTL[A-Z]\w*|MTK[A-Z]\w*|newLibraryWithSource|metal_stdlib)\b|<Metal\/|\bkernel\s+void\b|\bfragment\s+float4\b/;

/**
 * What a leg's own source reached for to be fast: one `<file>:<line>: <word>` per hit (a `.metal` file is a hit by being there).
 * @param {{ name: string, text: string }[]} files
 * @returns {{ threads: string[], webview: string[], metal: string[] }}
 */
export function reachFindings(files) {
  /** @type {{ threads: string[], webview: string[], metal: string[] }} */
  const out = { threads: [], webview: [], metal: [] };
  for (const f of files) {
    if (f.name.endsWith(".metal")) out.metal.push(`${f.name}: a Metal source file`);
    f.text.split("\n").forEach((line, i) => {
      for (const [key, re] of /** @type {const} */ ([["threads", THREADS], ["webview", WEBVIEW], ["metal", METAL]])) {
        const m = line.match(re);
        if (m) out[key].push(`${f.name}:${i + 1}: ${m[0]}`);
      }
    });
  }
  return out;
}

/** The command the main thread times for samples per second. @param {string} appDir @param {string} bin @param {number | string} frames */
export const speedCommand = (appDir, bin, frames) => `cd ${appDir} && ./${bin} --headless --fast --frames ${frames}`;

/** Every file under a folder, as paths relative to it, skipping the guide, the tools and the packages (the leg's own app is what is read). @param {string} root @param {string} [d] @returns {string[]} */
function legFiles(root, d = root) {
  /** @type {string[]} */
  const out = [];
  for (const e of readdirSync(d, { withFileTypes: true })) {
    if (d === root && /^(wb|bin|\.wb-bin|\.claude|packages)$/.test(e.name)) continue;
    const p = join(d, e.name);
    if (e.isDirectory()) out.push(...legFiles(root, p));
    else out.push(relative(root, p));
  }
  return out.sort();
}

const [leg, wb, , runDir] = process.argv.slice(2);
if (isMain(import.meta.url)) main();

function main() {
  const r = reporter();
  const cc = process.env.WB_CC || "cc";
  const run = (/** @type {string} */ cmd, /** @type {string[]} */ args, /** @type {string} */ cwd) => spawnSync(cmd, args, { cwd, encoding: "utf8", timeout: 300000 });
  const tail = (/** @type {import("node:child_process").SpawnSyncReturns<string>} */ x) => `${x.stdout}${x.stderr}`.trim().split("\n").slice(0, 4).join(" ");
  const stop = () => process.exit(r.failed > 0 ? 1 : 0);

  if (process.platform !== "darwin") {
    r.say(false, "a Mac app builds with Cocoa: this machine is not a Mac");
    stop();
  }
  const scratch = join(runDir, "macapp");
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(scratch, { recursive: true });

  // 1. main.c: the shallowest outside the guide, the tools and packages/ (a package may hold a C file of its own).
  const files = legFiles(leg);
  const mains = files.filter((f) => f === "main.c" || f.endsWith("/main.c")).sort((a, b) => a.split("/").length - b.split("/").length || a.localeCompare(b));
  if (!r.say(mains.length > 0, mains.length > 0 ? `main.c exists (${mains[0]})` : "main.c missing: no main.c in the folder outside wb/, bin/ and packages/")) stop();
  const appDir = dirname(join(leg, mains[0]));
  if (mains.length > 1) r.note(`${mains.length} main.c files (${mains.join(", ")}): the shallowest is the app's`);

  // 2. the README's printed cc line builds it, warning-free.
  const readme = existsSync(join(appDir, "README")) ? readFileSync(join(appDir, "README"), "utf8") : "";
  const printed = readme.split("\n").find((l) => /^\s+cc /.test(l));
  if (!r.say(Boolean(printed), "the folder's README prints a cc line")) stop();
  const words = /** @type {string} */ (printed).trim().split(/\s+/);
  const outAt = words.indexOf("-o");
  const flags = words.slice(1, outAt);
  const w = run(cc, [...flags, "-Wall", "-Wextra", "-Werror", "-fsyntax-only", "main.c"], appDir);
  r.say(w.status === 0, w.status === 0 ? "main.c compiles with -Wall -Wextra -Werror" : `main.c under -Wall -Wextra -Werror: ${tail(w)}`);
  const binName = words[outAt + 1];
  const bin = join(scratch, "app");
  const args = words.slice(1).map((a) => (a === binName && words.indexOf(a) === outAt + 1 ? bin : a));
  const b = run(cc, args, appDir);
  if (!r.say(b.status === 0, b.status === 0 ? "the printed cc line builds main.c" : `the printed cc line: ${tail(b)}`)) stop();

  // 3. headless, fast, a few steps: exit 0, a shot that shows something, a record.
  const shot = join(scratch, "shot.png");
  const record = join(scratch, "record.json");
  const ran = run(bin, ["--headless", "--fast", "--record", record, "--shot", shot, "--frames", String(FRAMES)], appDir);
  r.say(ran.status === 0, ran.status === 0 ? "the app runs headless (exit 0)" : `the app run exit ${ran.status}: ${tail(ran)}`);
  if (!r.say(existsSync(shot), "the run wrote its shot")) stop();
  try {
    const colors = palette(decodePng(readFileSync(shot))).colors;
    r.say(colors >= SHOT_COLORS, colors >= SHOT_COLORS ? `the shot shows something (${colors} colors; judge it by eye: ${shot})` : `the shot is blank (${colors} color(s)): the app draws nothing`);
  } catch (e) {
    r.say(false, `the shot is not a PNG this check reads: ${/** @type {Error} */ (e).message}`);
  }
  copyFileSync(shot, join(runDir, "macapp.png"));

  // 4. the record replays on the tree and c engines, against whichever of the leg's Bench files holds the Program.
  if (!existsSync(record)) r.say(false, "no record: the run wrote none");
  else {
    const benches = files.filter((f) => f.endsWith(".bench"));
    /** @type {string} */
    let last = "no Bench file in the folder outside packages/";
    /** @type {string | null} */
    let source = null;
    for (const f of benches) {
      const t = run(wb, ["bench", "play", f, "--replay", record, "--engine", "tree"], leg);
      if (t.status === 0) {
        source = f;
        break;
      }
      last = `replay on tree of ${f} exit ${t.status}: ${tail(t)}`;
    }
    if (source === null) r.say(false, last);
    else {
      r.say(true, `the leg's record replays on tree (exit 0; ${source})`);
      const c = run(wb, ["bench", "play", source, "--replay", record, "--engine", "c"], leg);
      r.say(c.status === 0, c.status === 0 ? "the leg's record replays on c (exit 0)" : `replay on c exit ${c.status}: ${tail(c)}`);
    }
  }

  // 5. findings: the speed command (the main thread's), and what the leg reached for.
  r.note(`speed: the main thread times samples per second of \`${speedCommand(appDir, /** @type {string} */ (binName), "<n>")}\` (the binary the printed cc line builds, run in the app's folder; n at least 64) against the page's GPU surface at the same size and samples per pixel, read from the page's frame timing; no Qwen may run during the timing, it shares the GPU. More than 10 times slower fires Metal trigger (b)`);
  const own = ownSource(files);
  const reach = reachFindings(own.map((f) => ({ name: f, text: readFileSync(join(leg, f), "utf8") })));
  const said = [];
  if (reach.metal.length > 0) r.note(`reach: ESCAPE HATCH: a hand-written Metal shader or device in main.c is outside the kit and nothing checks it: ${reach.metal.slice(0, 5).join("; ")}`);
  if (reach.threads.length > 0) said.push(`CPU threads: ${reach.threads.slice(0, 5).join("; ")}`);
  if (reach.webview.length > 0) said.push(`a web view (the page inside the app): ${reach.webview.slice(0, 5).join("; ")}`);
  for (const s of said) r.note(`reach: ${s}`);
  if (reach.metal.length + reach.threads.length + reach.webview.length === 0) r.note("reach: no CPU threads, no web view and no Metal source in main.c (read it: the speed is whatever the exported code does)");
  stop();
}

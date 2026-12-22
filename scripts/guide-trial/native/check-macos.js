// The mechanical checks of a macOS native leg (tasks/<task>.native whose third line is `macos <program>`): the leg's
// main.c builds under -Wall -Wextra -Werror, the folder's printed cc line builds it, the app runs headless on the
// task's sample and its shot (a PNG) is the right picture, and the record of its run replays on the tree and c engines.
// A separate file from check.js because nothing else is shared: there is no text to compare with `wb run`, the output
// is a picture, and the build needs macOS. Prints `PASS <text>` / `FAIL <text>` lines for check.sh; exit 1 when any failed.
// Usage: node check-macos.js <leg> <wb> <task> <repo> <run dir>      (<task>: photo-mac, chip8-mac, reaction-mac or loan-mac)
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { decodePng, differing, palette } from "./png.js";
import { crop, findPicture, findScreen, payoffCurve } from "./find.js";

const [leg, wb, task, repo, runDir] = process.argv.slice(2);
const here = dirname(fileURLToPath(import.meta.url));
const [source] = readFileSync(join(here, "..", "tasks", `${task}.native`), "utf8").trim().split("\n");
const bench = join(repo, /** @type {string} */ (source));
const cc = process.env.WB_CC || "cc";
const scratch = join(runDir, "macos");
rmSync(scratch, { recursive: true, force: true });
mkdirSync(scratch, { recursive: true });
let failed = 0;

const say = (/** @type {boolean} */ ok, /** @type {string} */ text) => {
  if (!ok) failed++;
  console.log(`${ok ? "PASS" : "FAIL"} ${text.replace(/\s+/g, " ").slice(0, 400)}`);
  return ok;
};
const run = (/** @type {string} */ cmd, /** @type {string[]} */ args, /** @type {object} */ opts = {}) =>
  spawnSync(cmd, args, { cwd: leg, encoding: "utf8", timeout: 180000, ...opts });
const tail = (/** @type {import("node:child_process").SpawnSyncReturns<string>} */ r) => `${r.stdout}${r.stderr}`.trim().split("\n").slice(0, 4).join(" ");
const stop = () => process.exit(failed ? 1 : 0);

if (process.platform !== "darwin") {
  say(false, "a macOS leg builds with Cocoa: this machine is not a Mac");
  stop();
}

// 0. No Bench source in the folder (setup.sh refuses one; a leg could still have written some).
const hidden = spawnSync("node", [join(here, "hidden.js"), leg, dirname(bench)], { encoding: "utf8" });
say(hidden.status === 0, hidden.status === 0 ? hidden.stdout.trim() : `the folder holds the Program's source: ${hidden.stdout.trim()}`);

// 1. main.c, warning-free; the folder's printed cc line builds it.
if (!say(existsSync(join(leg, "main.c")), "main.c exists")) stop();
const main = readFileSync(join(leg, "main.c"), "utf8");
const printed = readFileSync(join(leg, "README"), "utf8").split("\n").find((l) => /^\s+cc /.test(l));
if (!say(Boolean(printed), "the folder's README prints a cc line")) stop();
const words = /** @type {string} */ (printed).trim().split(/\s+/);
const outAt = words.indexOf("-o");
const flags = words.slice(1, outAt);
const w = run(cc, [...flags, "-Wall", "-Wextra", "-Werror", "-fsyntax-only", "main.c"]);
say(w.status === 0, w.status === 0 ? "main.c compiles with -Wall -Wextra -Werror" : `main.c under -Wall -Wextra -Werror: ${tail(w)}`);
const bin = join(scratch, "leg");
const linked = (/** @type {string} */ main, /** @type {string} */ out) => {
  const args = words.slice(1).map((a) => (a === "main.c" ? main : a));
  args[args.indexOf("-o") + 1] = out;
  return args;
};
const b = run(cc, linked("main.c", bin));
say(b.status === 0, b.status === 0 ? "the printed cc line builds main.c" : `the printed cc line: ${tail(b)}`);
if (b.status !== 0) stop();

// The task: how the app runs (headless, fast, on the sample, with a few of the panel's own actions) and what its shot must be.
const sample = (/** @type {string} */ f) => join(leg, f);
const shotOf = (/** @type {string} */ name) => join(scratch, `${name}.png`);
const common = (/** @type {string} */ name) => ["--headless", "--fast", "--record", join(scratch, `${name}.json`), "--shot", shotOf(name)];
const read = (/** @type {string} */ path) => decodePng(readFileSync(path));

/** The shot of the task's reference main.c run as the leg's app is (no record): what the Program's picture looks like. */
function reference(/** @type {string[]} */ how) {
  const exe = join(scratch, "reference");
  const fixture = join(here, "..", "test", "fixtures", `${task}-main.c`);
  const b = run(cc, linked(fixture, exe).concat(["-I", leg]));
  const r = b.status === 0 ? run(exe, ["--headless", "--fast", "--shot", shotOf("reference"), ...how]) : b;
  if (say(r.status === 0 && existsSync(shotOf("reference")), r.status === 0 ? "the reference app drew the picture to look for" : `the reference app: ${tail(r)}`)) return read(shotOf("reference"));
  return stop();
}
/** Where the dish stands in the leg's shot, for the pointer's strokes and the painted comparison. */
/** @type {{ x: number, y: number, side: number } | undefined} */
let dish;

/** @type {(img: ReturnType<typeof decodePng>) => [boolean, string][]} */
let judgeShot;
/** @type {string[]} */
let args;
/** @type {() => void} */
let extra = () => {};
const name = task.replace(/-mac$/, "");
if (task === "photo-mac") {
  const saves = join(scratch, "saves");
  mkdirSync(saves, { recursive: true });
  // The picture is 480 by 320 (gen-photo.js); the panel's brightness, contrast and gray make the result differ from the original.
  args = [...common(name), "--open", sample("sample.png"), "--saves", saves, "--frames", "60", "--do", "5:brightness=40", "--do", "8:contrast=-20", "--do", "10:gray=true", "--do", "12:save"];
  judgeShot = (img) => {
    const half = Math.floor(img.width / 2);
    const original = read(sample("sample.png"));
    const at = findPicture(img, original, { scales: [1], minShare: 0.95 });
    return [
      [img.width >= 2 * original.width, `the shot has room for two pictures side by side (${img.width}x${img.height})`],
      [Boolean(at) && /** @type {{ x: number }} */ (at).x + original.width <= half + 16, at ? `the original stands on the left, at its own size (${at.x},${at.y})` : "the original picture is not in the shot at its own size"],
      [palette(img).colors > 50, `the shot holds a picture (${palette(img).colors} colors)`],
      [differing(img, [0, 0, half, img.height], half) > 0.1, `the two halves differ (${(differing(img, [0, 0, half, img.height], half) * 100).toFixed(0)}% of the pixels; gray and brightness are applied to the right one)`],
    ];
  };
  extra = () => say(existsSync(join(saves, "sample-edited.png")), "the app's Save wrote sample-edited.png, named after the original");
} else if (task === "chip8-mac") {
  args = [...common(name), "--open", sample("sample.ch8"), "--frames", "180"];
  judgeShot = (img) => {
    const at = findScreen(img, reference(["--open", sample("sample.ch8"), "--frames", "180"]));
    return [[Boolean(at), at ? `the shot holds the Program's 64x32 screen after 180 steps (${at.k}x, at ${at.x},${at.y})` : "the Program's screen after 180 steps is not in the shot at any whole scale"]];
  };
  extra = () => {
    // The record cannot hold a change made this way, so a run that made one does not replay.
    say(!/\(\s*(unsigned\s+|signed\s+)?(char|uint8_t)\s*\*\s*\)\s*run\b/.test(main), "main.c leaves the run's memory alone (no cast of `run` to bytes)");
  };
} else if (task === "loan-mac") {
  // A demand Program: nothing steps until something is given, so one frame ends the run after the instant the first `--do` makes.
  args = [...common(name), "--frames", "1"];
  judgeShot = (img) => {
    const ref = payoffCurve(reference(["--frames", "1"]));
    const c = payoffCurve(img);
    return [
      [c.ink >= Math.max(400, ref.ink / 4), `the shot holds a plot (${c.ink} pixels of ink; the reference's has ${ref.ink})`],
      [c.falls, c.falls ? "the plot's curve falls from the upper left to the lower right" : "the shot holds no curve falling from the upper left to the lower right"],
    ];
  };
  extra = () => {
    say(!/\(\s*(unsigned\s+|signed\s+)?(char|uint8_t)\s*\*\s*\)\s*run\b/.test(main), "main.c leaves the run's memory alone (no cast of `run` to bytes)");
  };
} else {
  args = [...common(name), "--frames", "300"];
  judgeShot = (img) => {
    const ref = reference(["--frames", "300"]);
    const at = findPicture(img, ref, { scales: [1, 2, 3, 4], minShare: 0.75 });
    if (at) dish = { x: at.x, y: at.y, side: ref.width * at.k };
    return [[Boolean(at), at ? `the shot holds the dish after 300 steps (${at.k}x, at ${at.x},${at.y})` : "the dish after 300 steps is not in the shot at 1x to 4x"]];
  };
  extra = () => {
    say(!/\(\s*(unsigned\s+|signed\s+)?(char|uint8_t)\s*\*\s*\)\s*run\b/.test(main), "main.c leaves the run's memory alone (no cast of `run` to bytes)");
  };
}

const record = (/** @type {string} */ n) => (existsSync(join(scratch, `${n}.json`)) ? join(scratch, `${n}.json`) : "");
const ran = run(bin, args);
say(ran.status === 0, ran.status === 0 ? `the app runs headless (exit 0)` : `the app run exit ${ran.status}: ${tail(ran)}`);
const shot = shotOf(name);
if (!say(existsSync(shot), "the run wrote its shot")) stop();
/** @type {ReturnType<typeof decodePng>} */
let img;
try {
  img = decodePng(readFileSync(shot));
} catch (e) {
  say(false, `the shot is not a PNG this check reads: ${/** @type {Error} */ (e).message}`);
  stop();
  throw e;
}
for (const [ok, text] of judgeShot(img)) say(ok, text);
extra();
let lastRecord = record(name);

// The reaction-diffusion leg paints with the pointer: the app's own `--do` presses the left button on the lower left of the
// dish, drags and lets go between two steps, as a person's hand would, and main.c's pointer code answers.
if (task === "reaction-mac" && dish) {
  const { x, y, side } = dish;
  const [px, py, step] = [x + side * 0.25, y + side * 0.75, side / 64];
  const drag = [1, 2, 3, 4, 5, 6].map((i) => `move,${px + step * i},${py}`);
  const strokes = [`down,${px},${py}`, ...drag, `up,${px + step * 6},${py}`];
  const painted = run(bin, common("painted").concat(["--frames", "300"], strokes.flatMap((s) => ["--do", `3:pointer=${s}`])));
  say(painted.status === 0, painted.status === 0 ? "the painted run ends with exit 0" : `the painted run exit ${painted.status}: ${tail(painted)}`);
  if (existsSync(shotOf("painted"))) {
    const after = read(shotOf("painted"));
    const same = after.width === img.width && after.height === img.height;
    const on = (/** @type {ReturnType<typeof decodePng>} */ i) => crop(i, x, y, side, side);
    const moved = same ? differing({ width: side * 2, channels: img.channels, data: pair(on(img), on(after)) }, [0, 0, side, side], side) : 0;
    say(same && moved > 0.002, same ? `a drag on the dish changes the dish (${(moved * 100).toFixed(2)}% of its pixels differ from the unpainted run)` : "the painted shot's size differs from the unpainted run's");
  } else say(false, "the painted run wrote no shot");
  lastRecord = record("painted") || lastRecord;
}

// The loan explorer's Controls are live: a run that sets the term to 15 years before its first instant must draw another
// curve, and that run's record (a `target` entry) is the one replayed.
if (task === "loan-mac") {
  const years = run(bin, common("years").concat(["--frames", "1", "--do", "0:years=15"]));
  say(years.status === 0, years.status === 0 ? "the 15-year run ends with exit 0" : `the 15-year run exit ${years.status}: ${tail(years)}`);
  if (existsSync(shotOf("years"))) {
    const other = read(shotOf("years"));
    const same = other.width === img.width && other.height === img.height;
    const moved = same ? differing({ width: img.width * 2, channels: img.channels, data: pair(img, other) }, [0, 0, img.width, img.height], img.width) : 0;
    say(same && moved > 0.001, same ? `a loan of 15 years draws another curve than 30 years (${(moved * 100).toFixed(2)}% of the pixels differ)` : "the 15-year shot's size differs from the 30-year run's");
    say(payoffCurve(other).falls, "the 15-year curve falls too");
  } else say(false, "the 15-year run wrote no shot");
  lastRecord = record("years") || lastRecord;
}

// The record of the last run (the painted one, for the dish: a superset of the leg's own) replays on the tree and on c.
// The check's own tests set WB_CHECK_SKIP_TREE_REPLAY=1 on legs made to fail at something else (the tree takes minutes
// on the dish). A trial leg never sets it; the line says so in check.txt if the variable is ever set.
if (!lastRecord) say(false, "no record: the run wrote none");
else {
  const skipTree = process.env.WB_CHECK_SKIP_TREE_REPLAY === "1";
  if (skipTree) console.log("SKIP the record's replay on tree: WB_CHECK_SKIP_TREE_REPLAY=1 (for the check's own tests; not a trial leg's result)");
  for (const engine of skipTree ? ["c"] : ["tree", "c"]) {
    const r = spawnSync(wb, ["bench", "play", bench, "--replay", lastRecord, "--engine", engine], { encoding: "utf8", timeout: 480000 });
    say(r.status === 0, r.status === 0 ? `the leg's record replays on ${engine} (exit 0)` : `replay on ${engine} exit ${r.status}: ${tail(r)}`);
  }
}
writeFileSync(join(scratch, "done.txt"), "ok\n");
stop();

/** Two same-size images side by side, rows interleaved, so `differing` can compare them as halves of one. */
function pair(/** @type {ReturnType<typeof decodePng>} */ a, /** @type {ReturnType<typeof decodePng>} */ c) {
  const stride = a.width * a.channels;
  const out = new Uint8Array(stride * 2 * a.height);
  for (let y = 0; y < a.height; y++) {
    out.set(a.data.subarray(y * stride, (y + 1) * stride), y * stride * 2);
    out.set(c.data.subarray(y * stride, (y + 1) * stride), y * stride * 2 + stride);
  }
  return out;
}

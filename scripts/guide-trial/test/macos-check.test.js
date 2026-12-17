// The parts of the macOS check and run that need no Mac build: finding a task's picture inside a leg's own layout,
// what counts as the Program's source in a folder, and ending what a leg left running.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { crop, findPicture, findScreen, payoffCurve } from "../native/find.js";
import { decodePng } from "../native/png.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");

/** An RGB image of one color per pixel, from a function. */
function image(/** @type {number} */ width, /** @type {number} */ height, /** @type {(x: number, y: number) => number[]} */ at) {
  const data = new Uint8Array(width * height * 3);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) data.set(at(x, y), (y * width + x) * 3);
  return { width, height, channels: 3, data };
}
const noise = image(24, 16, (x, y) => [(x * 37 + y * 11) % 256, (x * 5 + y * 71) % 256, (x * y * 13) % 256]);
/** `ref` drawn at `k` times its size at (ox, oy) on a gray canvas. */
function placed(/** @type {ReturnType<typeof image>} */ ref, /** @type {number} */ w, /** @type {number} */ h, /** @type {number} */ ox, /** @type {number} */ oy, /** @type {number} */ k) {
  return image(w, h, (x, y) => {
    const rx = Math.floor((x - ox) / k);
    const ry = Math.floor((y - oy) / k);
    if (x < ox || y < oy || rx >= ref.width || ry >= ref.height) return [40, 40, 40];
    const p = (ry * ref.width + rx) * 3;
    return [...ref.data.subarray(p, p + 3)];
  });
}

test("findPicture finds a picture among a leg's labels and controls, at its size or twice it", () => {
  assert.deepEqual(findPicture(placed(noise, 80, 60, 7, 9, 1), noise, { scales: [1, 2] }), { x: 7, y: 9, k: 1 });
  assert.deepEqual(findPicture(placed(noise, 80, 60, 3, 4, 2), noise, { scales: [1, 2] }), { x: 3, y: 4, k: 2 });
});

test("findPicture takes a few covered pixels when asked, and refuses another picture", () => {
  const covered = placed(noise, 64, 48, 0, 0, 1);
  covered.data.fill(255, 0, 64 * 3); // a line of text over the top row
  assert.equal(findPicture(covered, noise, { scales: [1] }), null);
  assert.deepEqual(findPicture(covered, noise, { scales: [1], minShare: 0.9 }), { x: 0, y: 0, k: 1 });
  const other = image(24, 16, (x, y) => [(x + y) % 256, 0, 0]);
  assert.equal(findPicture(placed(other, 64, 48, 0, 0, 1), noise, { scales: [1, 2], minShare: 0.9 }), null);
});

const lit = (/** @type {number} */ x, /** @type {number} */ y) => (x - 6) ** 2 + (y - 12) ** 2 < 14;
const screen = image(64, 32, (x, y) => (lit(x, y) ? [255, 255, 255] : [0, 0, 0]));

test("findScreen finds the Program's screen in a leg's colors, offset and scale, beside its readouts", () => {
  const green = image(64, 32, (x, y) => (lit(x, y) ? [128, 240, 144] : [12, 20, 12]));
  assert.deepEqual(findScreen(placed(green, 512, 496, 0, 0, 8), screen), { x: 0, y: 0, k: 8 });
  assert.deepEqual(findScreen(placed(screen, 520, 320, 12, 12, 4), screen), { x: 12, y: 12, k: 4 });
});

test("findScreen refuses a blank screen and a screen with other pixels lit", () => {
  assert.equal(findScreen(image(256, 128, () => [0, 0, 0]), screen), null);
  const moved = image(64, 32, (x, y) => (lit(x - 1, y) ? [255, 255, 255] : [0, 0, 0]));
  moved.data.fill(255, (20 * 64 + 40) * 3, (20 * 64 + 41) * 3);
  assert.equal(findScreen(placed(moved, 256, 128, 0, 0, 4), screen), null);
});

test("crop cuts a region out", () => {
  const c = crop(placed(noise, 64, 48, 5, 6, 1), 5, 6, 24, 16);
  assert.deepEqual([...c.data], [...noise.data]);
});

test("the leg's own run record, whatever its name, is not the Program's source", () => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-hidden-")));
  const leg = join(root, "leg");
  const src = join(root, "src");
  mkdirSync(join(leg, "proof"), { recursive: true });
  mkdirSync(src);
  writeFileSync(join(src, "p.bench"), "pub let a_line_of_the_program_that_is_long_enough_to_count = 1\n");
  const run = () => spawnSync("node", [join(dir, "native/hidden.js"), leg, src], { encoding: "utf8" });
  writeFileSync(join(leg, "proof/run.bench"), '{"catchUp":"1/15","format":"wb-run-record","hashes":[]}');
  assert.equal(run().status, 0, run().stdout);
  writeFileSync(join(leg, "proof/copy.bench"), "bench 1\n");
  const r = run();
  assert.equal(r.status, 1, r.stdout);
  assert.match(r.stdout, /copy\.bench/);
  assert.doesNotMatch(r.stdout, /run\.bench/);
});

const alive = (/** @type {number} */ pid) => {
  try {
    process.kill(pid, 0);
    // A killed child not yet reaped is a zombie: not running.
    return !spawnSync("ps", ["-o", "stat=", "-p", String(pid)], { encoding: "utf8" }).stdout.startsWith("Z");
  } catch {
    return false;
  }
};

test("run.sh ends every process the leg left with its cwd in the leg folder, and no other", async () => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-reap-")));
  const leg = join(root, "trial", "photo-mac-sonnet");
  const fake = join(root, "fakebin");
  mkdirSync(leg, { recursive: true });
  mkdirSync(`${leg}.run`);
  mkdirSync(fake);
  writeFileSync(join(leg, "README"), "x\n");
  writeFileSync(`${leg}.run/settings.json`, "{}\n");
  // Three left behind in the leg folder or under it, one of which ignores TERM.
  writeFileSync(
    join(fake, "claude"),
    `#!/bin/sh
sleep 60 >/dev/null 2>&1 &
echo $! >> "${root}/pids"
mkdir -p sub && cd sub
sleep 60 >/dev/null 2>&1 &
echo $! >> "${root}/pids"
perl -e '$SIG{TERM}="IGNORE"; sleep 60' >/dev/null 2>&1 &
echo $! >> "${root}/pids"
sleep 0.2
`,
  );
  chmodSync(join(fake, "claude"), 0o755);
  const outside = spawn("sleep", ["60"], { cwd: root, stdio: "ignore" });
  try {
    const env = { ...process.env, WB_TRIAL_DIR: join(root, "trial"), PATH: `${fake}:${process.env.PATH}` };
    delete (/** @type {Record<string, string | undefined>} */ (env).ARM);
    const r = spawnSync("bash", [join(dir, "run.sh"), "photo-mac", "sonnet"], { env, encoding: "utf8", timeout: 30000 });
    assert.equal(r.status, 0, r.stdout + r.stderr);
    const pids = readFileSync(join(root, "pids"), "utf8").trim().split("\n").map(Number);
    assert.equal(pids.length, 3);
    assert.deepEqual(pids.filter(alive), []);
    assert.ok(alive(/** @type {number} */ (outside.pid)), "a process outside the leg folder is left alone");
    assert.match(r.stdout, /ended 3 processes/);
  } finally {
    outside.kill("SIGKILL");
  }
});

test("the macOS leg note asks for no window, no screen capture and nothing left running", () => {
  const note = readFileSync(join(dir, "LEG-NOTE-macos.md"), "utf8");
  assert.match(note, /Do not open a window/);
  assert.match(note, /capture the screen/);
  assert.match(note, /leave nothing running/);
});

/** A dark plot with a curve falling from the top left to the bottom right (`line` of them thick), and optional axes. */
const plot = (/** @type {(x: number) => number} */ f, axes = false) =>
  image(240, 150, (x, y) => {
    if (Math.abs(y - f(x)) < 1.5 && x > 10 && x < 230) return [255, 196, 64];
    if (axes && (x === 10 || y === 140)) return [120, 130, 150];
    return [18, 24, 38];
  });
const fall = (/** @type {number} */ x) => 10 + ((x - 10) / 220) ** 2 * 120;

test("payoffCurve takes a falling line, with axes or not, in any colors", () => {
  for (const axes of [false, true]) {
    const c = payoffCurve(plot(fall, axes));
    assert.ok(c.ink > 400, `ink ${c.ink}`);
    assert.ok(c.falls, `falls (axes ${axes})`);
  }
  const dark = image(240, 150, (x, y) => (Math.abs(y - fall(x)) < 1.5 && x > 10 && x < 230 ? [20, 20, 20] : [235, 235, 235]));
  assert.ok(payoffCurve(dark).falls);
});

test("payoffCurve refuses a blank shot, a flat line and a line that rises", () => {
  assert.equal(payoffCurve(image(240, 150, () => [0, 0, 0])).falls, false);
  assert.equal(payoffCurve(plot(() => 70)).falls, false);
  assert.equal(payoffCurve(plot((x) => 140 - (fall(x) - 10))).falls, false);
  assert.ok(payoffCurve(plot(() => 70)).ink > 400);
});

// Two false negatives from the 2026-12-16 runs, kept as shots of the legs that hit them (loan-mac-qwen, chip8-mac-haiku)
// and of the loan reference main, which a fix must not break.
const loanShot = decodePng(readFileSync(join(dir, "test/fixtures/loan-mac-qwen-shot.png")));
const loanRefShot = decodePng(readFileSync(join(dir, "test/fixtures/loan-mac-reference-shot.png")));
const chip8Shot = decodePng(readFileSync(join(dir, "test/fixtures/chip8-mac-haiku-shot.png")));
const chip8RefShot = decodePng(readFileSync(join(dir, "test/fixtures/chip8-mac-reference-shot.png")));

test("payoffCurve judges the curve's own color on a tinted page with a white plot, a filled area and a grid", () => {
  // The most common color here is the fill under the curve, not the page; the old check took it as the background,
  // called every other pixel ink and found no curve falling.
  const c = payoffCurve(loanShot);
  assert.ok(c.falls, `the saved loan shot's curve falls (ink ${c.ink})`);
  assert.ok(c.ink >= 400, `the shot holds a plot (${c.ink} pixels of curve)`);
});

test("payoffCurve still takes the reference main's dark plot, and still refuses a blank shot of that size", () => {
  const c = payoffCurve(loanRefShot);
  assert.ok(c.falls, `the reference shot's curve falls (ink ${c.ink})`);
  assert.ok(c.ink >= 400);
  assert.equal(payoffCurve(image(960, 560, () => [247, 247, 242])).falls, false);
});

test("findScreen takes a CHIP-8 screen drawn as cells with gaps, matching on the lit-cell centers", () => {
  // The leg drew each 64x32 pixel as a 9x9 cell inside a 10x10 block; the old check sampled the block's far corner,
  // which fell in the gap, and refused the screen.
  assert.deepEqual(findScreen(chip8Shot, chip8RefShot), { x: 0, y: 0, k: 10 });
});

test("findScreen still takes the reference main's own screen at 1x", () => {
  assert.deepEqual(findScreen(chip8RefShot, chip8RefShot), { x: 0, y: 0, k: 1 });
});

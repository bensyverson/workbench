// check.sh's macOS native steps against a real `wb` and Apple's clang (each builds the exported folder, runs it headless and
// replays its record on the tree and c engines: a minute a leg with a debug wb). A reference main.c per task (test/fixtures)
// passes every step; a main.c that draws nothing, paints nothing or takes the run as bytes fails the step it should and no other.
// `wb` is $WB_BIN, else the main checkout's release build; it must know `--platform macos` (a stale release does not: skipped).
// A `wb` that knows macos but whose exported app predates `--do <n>:pointer=` fails every leg loudly (it is stale, not absent).
import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const common = spawnSync("git", ["-C", dir, "rev-parse", "--path-format=absolute", "--git-common-dir"], { encoding: "utf8" }).stdout.trim();
const wb = process.env.WB_BIN ?? join(process.env.WB_MAIN ?? dirname(common), "target/release/wb");
const knowsMacos = existsSync(wb) && spawnSync(wb, ["export", "c", "--help"], { encoding: "utf8" }).stdout.includes("macos");
// the exported app's usage text is in the binary, so a build older than `--do pointer=` lacks this line
const knowsPointer = knowsMacos && readFileSync(wb).includes("pointer=<down|move|up>");
const REBUILD = "cargo build --release -p wb-cli (in the checkout that owns the binary), or point WB_BIN at a current build";
const skip = (process.platform !== "darwin" && "needs macOS") || (!knowsMacos && `${wb} is missing or has no --platform macos: set WB_BIN`) || (spawnSync("sh", ["-c", "command -v cc"]).status !== 0 && "no cc");

/** Runs a command to its end without blocking the other legs: its exit status and what it printed.
 * @param {string[]} args @param {NodeJS.ProcessEnv} env @returns {Promise<{ status: number | null, out: string }>} */
const bash = (args, env) =>
  new Promise((resolve, reject) => {
    let out = "";
    const child = spawn("bash", args, { env, stdio: ["ignore", "pipe", "pipe"] });
    child.stdout.on("data", (d) => (out += d));
    child.stderr.on("data", (d) => (out += d));
    child.on("error", reject);
    child.on("close", (status) => resolve({ status, out }));
  });

// The tree replays 300 frames of the dish in about two and a half minutes. The reference leg proves it does; a leg here
// that must fail for its picture or its pointer asks check-macos.js to leave that one replay out, and still replays on c.
// The release tier (`WB_SWEEP=full`) leaves nothing out.
const FULL = process.env.WB_SWEEP === "full";
const NO_TREE = { WB_CHECK_SKIP_TREE_REPLAY: FULL ? "" : "1" };
const DISH_TREE = FULL ? /PASS the leg's record replays on tree/ : /^SKIP the record's replay on tree/m;

const leg = async (/** @type {string} */ task, /** @type {string} */ main, /** @type {NodeJS.ProcessEnv} */ extra = {}) => {
  assert.ok(knowsPointer, `${wb} is older than the macOS app's \`--do <n>:pointer=\`: rebuild it: ${REBUILD}`);
  const trial = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-macos-e2e-")));
  const env = { ...process.env, WB_CHECK_SKIP_TREE_REPLAY: "", ...extra, WB_TRIAL_DIR: trial, WB_BIN: wb };
  const s = await bash([join(dir, "setup.sh"), task, "sonnet"], env);
  assert.equal(s.status, 0, s.out);
  const l = join(trial, `${task}-sonnet`);
  writeFileSync(join(l, "REPORT.md"), "# report\n");
  if (main.endsWith(".c")) copyFileSync(main, join(l, "main.c"));
  else writeFileSync(join(l, "main.c"), main);
  const r = await bash([join(dir, "check.sh"), l], env);
  return { r, log: readFileSync(`${l}.run/check.txt`, "utf8") };
};

const BLANK = '#include "wb_macos.h"\nvoid wb_macos_setup(wb_macos_config *c) { c->width = 64; c->height = 32; }\n';

// Each leg has a folder of its own. The reference dish leg is most of the time (its tree replay), so the legs overlap.
describe("the macOS steps", { concurrency: 4 }, () => {
for (const task of ["photo-mac", "chip8-mac", "reaction-mac", "loan-mac"]) {
  test(`${task}: the reference main.c passes every macOS step`, { skip, timeout: 900000 }, async () => {
    const { r, log } = await leg(task, join(dir, `test/fixtures/${task}-main.c`));
    assert.equal(r.status, 0, log);
    assert.doesNotMatch(log, /^FAIL/m);
    assert.match(log, /PASS the leg's record replays on tree/);
    assert.match(log, /PASS the leg's record replays on c/);
    assert.doesNotMatch(log, /^SKIP/m);
  });

  test(`${task}: a main.c that draws nothing builds clean and fails the picture`, { skip, timeout: 900000 }, async () => {
    const dish = task === "reaction-mac";
    const { r, log } = await leg(task, BLANK, dish ? NO_TREE : {});
    assert.equal(r.status, 1, log);
    assert.match(log, /PASS main\.c compiles with -Wall -Wextra -Werror/);
    assert.match(log, /PASS the printed cc line builds main\.c/);
    assert.match(log, /FAIL /);
    assert.match(log, /PASS the leg's record replays on c/);
    assert.match(log, dish ? DISH_TREE : /PASS the leg's record replays on tree/);
  });
}

test("reaction-mac: a main.c that draws the dish but takes no pointer fails the paint step alone", { skip, timeout: 900000 }, async () => {
  const ref = readFileSync(join(dir, "test/fixtures/reaction-mac-main.c"), "utf8");
  const noPointer = ref.slice(0, ref.indexOf("wb_status wb_macos_pointer"));
  const { r, log } = await leg("reaction-mac", noPointer, NO_TREE);
  assert.equal(r.status, 1, log);
  assert.match(log, DISH_TREE);
  assert.match(log, /PASS the leg's record replays on c/);
  assert.match(log, /FAIL a drag on the dish changes the dish/);
  assert.equal(log.match(/^FAIL/gm)?.length, 1, log);
});

// The loan curve drawn from nothing the Program holds (a fixed picture): a plot that falls, but the Controls change nothing.
test("loan-mac: a main.c that draws a fixed curve fails the live-Controls step alone", { skip, timeout: 900000 }, async () => {
  const main = `#include "wb_macos.h"
void wb_macos_setup(wb_macos_config *c) { c->width = 480; c->height = 300; }
void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  (void)run;
  for (int x = 20; x < 460; x++) {
    double t = (x - 20) / 440.0;
    int y = 10 + (int)(t * t * 260);
    for (int d = 0; d < 3; d++) canvas->rgba[((size_t)(y + d) * canvas->width + x) * 4 + 1] = 255;
  }
}
`;
  const { r, log } = await leg("loan-mac", main);
  assert.equal(r.status, 1, log);
  assert.match(log, /PASS the plot's curve falls/);
  assert.match(log, /FAIL a loan of 15 years draws another curve/);
  assert.equal(log.match(/^FAIL/gm)?.length, 1, log);
});

// A leg lays out what the request asks around the Program's picture: the check looks for the picture, not a shape.
const AROUND = `
void around_setup(wb_macos_config *c);
void wb_macos_setup(wb_macos_config *c) { around_setup(c); c->width = 320; c->height = 300; }
wb_status wb_macos_key(wb_app_run *run, const wb_key *key) { (void)run; (void)key; return WB_OK; }
`;

test("chip8-mac: the screen at 4x among readouts, with a key function for its speed, passes", { skip, timeout: 900000 }, async () => {
  const ref = readFileSync(join(dir, "test/fixtures/chip8-mac-main.c"), "utf8").replace("void wb_macos_setup", "void around_setup");
  const drawn = ref.replace("void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {", `static void screen(wb_app_run *run, wb_canvas *canvas) {`);
  const main = `${drawn}${AROUND}
void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  static uint8_t small[64 * 32 * 4];
  wb_canvas c = {64, 32, small};
  int x, y;
  screen(run, &c);
  for (y = 0; y < 128; y++)
    for (x = 0; x < 256; x++) __builtin_memcpy(canvas->rgba + ((size_t)(y + 6) * canvas->width + x + 10) * 4, small + (y / 4 * 64 + x / 4) * 4, 4);
}
`;
  const { r, log } = await leg("chip8-mac", main);
  assert.equal(r.status, 0, log);
  assert.match(log, /PASS the shot holds the Program's 64x32 screen after 180 steps \(4x, at 10,6\)/);
});

test("chip8-mac: a main.c that takes the run as bytes fails that step alone", { skip, timeout: 900000 }, async () => {
  const ref = readFileSync(join(dir, "test/fixtures/chip8-mac-main.c"), "utf8");
  const { r, log } = await leg("chip8-mac", ref.replace("machine_State state = machine_state(run);", "machine_State state = machine_state(run);\n  (void)(unsigned char *)run;"));
  assert.equal(r.status, 1, log);
  assert.match(log, /FAIL main\.c leaves the run's memory alone/);
  assert.equal(log.match(/^FAIL/gm)?.length, 1, log);
});

test("a main.c with a warning fails the -Wall -Wextra -Werror step", { skip, timeout: 900000 }, async () => {
  const { r, log } = await leg("chip8-mac", '#include "wb_macos.h"\nvoid wb_macos_setup(wb_macos_config *c) { int unused; c->width = 64; }\n');
  assert.equal(r.status, 1, log);
  assert.match(log, /FAIL main\.c under -Wall -Wextra -Werror/);
});
});

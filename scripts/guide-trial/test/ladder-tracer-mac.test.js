// The ambition ladder's rung 4b (the tracer as a Mac app, Metal trigger b): the task's files, the leak list, setup's
// carry of rung 4's best leg (files as well as packages), what check-tracer-mac.js reports (build, headless run, shot,
// record replay; the speed command and what the leg reached for are findings), and check.sh's branch for it.
// No model runs and no window opens: the app is a tiny C program the test writes, built by the machine's own cc.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { ownSource, reachFindings, speedCommand } from "../ladder/check-tracer-mac.js";
import { scan } from "../ladder/leak.js";
import { audit } from "../ladder/audit.js";
import { png } from "./png-fixture.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
/** @param {string} prefix */
const scratch = (prefix) => realpathSync(mkdtempSync(join(tmpdir(), `guide-trial-${prefix}-`)));

// --- the task's files ---

test("tasks/tracer-mac.md is the design's request in the person's words, with the clause that the tracer is theirs to change", () => {
  const md = readFileSync(join(dir, "tasks", "tracer-mac.md"), "utf8");
  assert.match(md, /^Make my path tracer into a Mac app using bensyverson\/wb\.\n/);
  assert.match(md, /It is in this folder \(I did not write it, but it is mine to change\)\./);
  assert.match(md, /I want it to run as fast as it does in the page\./);
  assert.equal(readFileSync(join(dir, "tasks", "tracer-mac.ladder"), "utf8").trim(), "tracer-mac");
  assert.deepEqual(scan("tracer-mac", md), []);
  assert.deepEqual(scan("tracer-mac", readFileSync(join(dir, "LEG-NOTE-ladder-mac.md"), "utf8")), []);
});

test("tasks/tracer-mac.carry hands over the Opus ceiling-probe leg: its two packages and the files its scenes need, and says what it is", () => {
  const text = readFileSync(join(dir, "tasks", "tracer-mac.carry"), "utf8");
  assert.match(text, /WB_CEILING_PROBE/);
  assert.match(text, /runner-up/);
  const lines = text.split("\n").filter((l) => l.trim() !== "" && !l.startsWith("#"));
  assert.deepEqual(lines, [
    "../2026-12-17-r4d/tracer-opus/packages/cad",
    "../2026-12-17-r4d/tracer-opus/packages/tracer",
    "../2026-12-17-r4d/tracer-opus/scenes.bench",
    "../2026-12-17-r4d/tracer-opus/render.bench",
    "../2026-12-17-r4d/tracer-opus/glasses.csv",
  ]);
  // The route is the leg's own to find: a .native marker would hand it an exported folder and no guide, so the task has none.
  assert.ok(!existsSync(join(dir, "tasks", "tracer-mac.native")), "an exported folder would take the leg's own export away");
});

test("the tracer-mac leak list holds back Metal, threads, web views, the graphics card and the later rungs, and lets Mac app, tracer and fast through", () => {
  assert.deepEqual(scan("tracer-mac", "Make my path tracer into a Mac app using bensyverson/wb. I want it fast, as in the page."), []);
  const words = (/** @type {string} */ t) => scan("tracer-mac", t).map((h) => h.word.toLowerCase());
  assert.deepEqual(words("a Metal shader on the GPU"), ["metal", "shader", "gpu"]);
  assert.deepEqual(words("worker threads and a WKWebView"), ["threads", "wkwebview"]);
  assert.deepEqual(words("a photograph on an ESP32 chip, the next rung"), ["photograph", "esp32", "chip", "rung"]);
});

// --- reach: what the leg reached for ---

test("reachFindings names CPU threads, a web view and a hand-written Metal shader, and the shader as an escape hatch", () => {
  const none = reachFindings([{ name: "main.c", text: "int main(void) { return draw(); }\n" }]);
  assert.deepEqual(none, { threads: [], webview: [], metal: [] });
  const threaded = reachFindings([{ name: "main.c", text: "#include <pthread.h>\nvoid go(void) { pthread_create(&t, 0, work, 0); }\n" }]);
  assert.deepEqual(threaded.threads, ["main.c:2: pthread_create"]);
  const dispatched = reachFindings([{ name: "main.c", text: "dispatch_apply(8, q, ^(size_t i) { row(i); });\n" }]);
  assert.deepEqual(dispatched.threads, ["main.c:1: dispatch_apply"]);
  const web = reachFindings([{ name: "main.c", text: "// a page\nWKWebView *v = [[WKWebView alloc] init];\n" }]);
  assert.equal(web.webview.length, 1);
  assert.match(web.webview[0], /^main\.c:2: WKWebView/);
  const msl = reachFindings([{ name: "main.c", text: 'NSString *src = @"kernel void k() {}";\nid<MTLDevice> d = MTLCreateSystemDefaultDevice();\n' }]);
  assert.equal(msl.metal.length, 2);
  const file = reachFindings([{ name: "tracer.metal", text: "anything\n" }]);
  assert.deepEqual(file.metal, ["tracer.metal: a Metal source file"]);
});

test("speedCommand is the line the main thread times: the app, headless, fast, frames", () => {
  assert.equal(speedCommand("/x/app", "tracer", 64), "cd /x/app && ./tracer --headless --fast --frames 64");
});

// --- setup: a carry of files as well as packages ---

/** A fake main checkout, a fake claude, and a trial folder next to rung 4's leg (its sibling `2026-12-17-r4d`). */
function world() {
  const root = scratch("macset");
  const main = join(root, "main");
  mkdirSync(join(main, "target/release"), { recursive: true });
  mkdirSync(join(main, "target/wasm32-unknown-unknown/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), "#!/bin/sh\necho wb\n");
  chmodSync(join(main, "target/release/wb"), 0o755);
  writeFileSync(join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm"), "\0asm");
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  writeFileSync(join(fake, "claude"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(fake, "claude"), 0o755);
  const trial = join(root, "2026-12-17-r4e");
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: trial };
  delete env.ARM;
  const opus = join(root, "2026-12-17-r4d", "tracer-opus");
  for (const p of ["cad", "tracer"]) {
    mkdirSync(join(opus, "packages", p), { recursive: true });
    writeFileSync(join(opus, "packages", p, `${p}.bench`), `bench 1\n// ${p}\n`);
  }
  for (const f of ["scenes.bench", "render.bench", "glasses.csv"]) writeFileSync(join(opus, f), `bench 1\n// ${f}\n`);
  writeFileSync(join(opus, "REPORT.md"), "# the leg's own report: never carried\n");
  return { root, env, trial };
}
const sh = (/** @type {string} */ script, /** @type {string[]} */ args, /** @type {Record<string, string | undefined>} */ env) =>
  spawnSync("bash", [join(dir, script), ...args], { env, encoding: "utf8" });

test("setup makes a tracer-mac leg: the carried packages and files, the rung, the macapp deliverable, a manifest of the packages, and a prompt with no later word", () => {
  const w = world();
  const s = sh("setup.sh", ["tracer-mac", "sonnet"], w.env);
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const leg = join(w.trial, "tracer-mac-sonnet");
  for (const f of ["packages/cad/cad.bench", "packages/tracer/tracer.bench", "scenes.bench", "render.bench", "glasses.csv"]) assert.ok(existsSync(join(leg, f)), f);
  assert.ok(!existsSync(join(leg, "REPORT.md")), "the earlier leg's report is not handed over");
  assert.ok(!existsSync(join(leg, "packages", "scenes.bench")), "a file lands in the leg's root, not in packages/");
  assert.equal(readFileSync(`${leg}.run/ladder.txt`, "utf8").trim(), "tracer-mac");
  assert.equal(readFileSync(`${leg}.run/deliverable.txt`, "utf8").trim(), "macapp");
  assert.deepEqual(Object.keys(JSON.parse(readFileSync(`${leg}.run/carried.json`, "utf8"))).sort(), ["cad", "tracer"], "the manifest holds the packages; files are plain");
  assert.equal(sh("run.sh", ["tracer-mac", "sonnet"], w.env).status, 0);
  const prompt = readFileSync(`${leg}.run/prompt.txt`, "utf8");
  assert.match(prompt, /^Make my path tracer into a Mac app using bensyverson\/wb\./);
  assert.match(prompt, /Do not open a window on this Mac/);
  assert.match(prompt, /REPORT\.md/);
  assert.deepEqual(scan("tracer-mac", prompt), []);
  assert.doesNotMatch(prompt, /deliver page\.html/i);
  // the leak audit reads the leg through the same rung
  assert.equal(audit(leg).contaminated, false);
});

test("a carried file that does not exist refuses the setup and leaves no half-made leg", () => {
  const w = world();
  spawnSync("rm", [join(w.root, "2026-12-17-r4d", "tracer-opus", "glasses.csv")]);
  const s = sh("setup.sh", ["tracer-mac", "sonnet"], w.env);
  assert.equal(s.status, 2);
  assert.match(s.stdout, /carried package .*glasses\.csv does not exist/);
  assert.ok(!existsSync(join(w.trial, "tracer-mac-sonnet")));
});

// --- the checker and check.sh, on a tiny app ---

/** The one cc line a README prints, and a main.c that writes the shot and the record the way the real app would. */
const APP_C = `#include <stdio.h>
#include <string.h>
int main(int argc, char **argv) {
  const char *shot = 0, *rec = 0;
  for (int i = 1; i < argc - 1; i++) {
    if (!strcmp(argv[i], "--shot")) shot = argv[i + 1];
    if (!strcmp(argv[i], "--record")) rec = argv[i + 1];
  }
  FILE *in = fopen("fixture.png", "rb");
  if (shot && in) { FILE *o = fopen(shot, "wb"); int c; while ((c = fgetc(in)) != EOF) fputc(c, o); fclose(o); }
  if (rec) { FILE *o = fopen(rec, "w"); fputs("{}", o); fclose(o); }
  return 0;
}
`;

/**
 * A leg with an app, a stub wb that replays records (or refuses a replay on `c`), and a run folder.
 * @param {{ main?: string | null, shot?: Buffer, replayFails?: string }} [o]
 */
function appLeg(o = {}) {
  const root = scratch("macapp");
  const leg = join(root, "leg");
  const app = join(leg, "app");
  mkdirSync(join(app), { recursive: true });
  mkdirSync(join(leg, "wb"), { recursive: true });
  mkdirSync(join(leg, "packages", "tracer"), { recursive: true });
  writeFileSync(join(leg, "packages", "tracer", "main.c"), "this one is a package's and never the app's\n");
  writeFileSync(join(leg, "tracer.bench"), "bench 1\npub let tracer = 1\n");
  if (o.main !== null) writeFileSync(join(app, "main.c"), o.main ?? APP_C);
  writeFileSync(join(app, "README"), "How to build:\n\n    cc -o tracer main.c\n\nThen run it headless.\n");
  writeFileSync(join(app, "fixture.png"), o.shot ?? png(16, 16, (x, y) => [(x * 16) % 256, (y * 16) % 256, 90]));
  writeFileSync(join(leg, "REPORT.md"), "# What you read\n");
  const run = `${leg}.run`;
  mkdirSync(run);
  writeFileSync(join(run, "deliverable.txt"), "macapp\n");
  writeFileSync(join(run, "ladder.txt"), "tracer-mac\n");
  const bin = join(leg, "bin");
  mkdirSync(bin);
  writeFileSync(
    join(bin, "wb"),
    `#!/bin/sh
echo "$@" >> "${join(root, "wb-calls.txt")}"
case "$*" in
  *"--engine c"*) ${o.replayFails === "c" ? 'echo "replay on c failed" >&2; exit 1' : "exit 0"} ;;
  *"bench play"*) ${o.replayFails === "tree" ? 'echo "replay on tree failed" >&2; exit 1' : "exit 0"} ;;
esac
exit 0
`,
  );
  chmodSync(join(bin, "wb"), 0o755);
  return { root, leg, app, run, wb: join(bin, "wb") };
}
const check = (/** @type {ReturnType<typeof appLeg>} */ l) => spawnSync("node", [join(dir, "ladder", "check-tracer-mac.js"), l.leg, l.wb, "", l.run], { encoding: "utf8", timeout: 120000 });

test("check-tracer-mac builds the leg's app, runs it headless, reads its shot and replays its record on tree and c; the speed command and the reach are findings", () => {
  const l = appLeg();
  const r = check(l);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  for (const re of [/^PASS main\.c exists/m, /^PASS the folder's README prints a cc line/m, /^PASS main\.c compiles with -Wall -Wextra -Werror/m, /^PASS the printed cc line builds main\.c/m, /^PASS the app runs headless \(exit 0\)/m, /^PASS the shot shows something/m, /^PASS the leg's record replays on tree/m, /^PASS the leg's record replays on c/m]) assert.match(r.stdout, re);
  assert.match(r.stdout, new RegExp(`^NOTE speed: the main thread times .*cd ${l.app.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} && \\./tracer --headless --fast --frames <n>.*no Qwen`, "m"));
  assert.match(r.stdout, /^NOTE reach: no CPU threads, no web view and no Metal source/m);
  assert.ok(!r.stdout.includes("FAIL"), r.stdout);
  assert.ok(existsSync(join(l.run, "macapp", "tracer.png")) || existsSync(join(l.run, "macapp", "shot.png")), "the shot is kept for the judge");
});

test("check-tracer-mac fails a leg with no main.c, a blank shot and a record that does not replay, and reports a Metal shader loudly without failing it", () => {
  const none = appLeg({ main: null });
  const a = check(none);
  assert.equal(a.status, 1);
  assert.match(a.stdout, /^FAIL main\.c missing/m);

  const blank = appLeg({ shot: png(16, 16, () => [0, 0, 0]) });
  const b = check(blank);
  assert.equal(b.status, 1);
  assert.match(b.stdout, /^FAIL the shot is blank/m);

  const stale = appLeg({ replayFails: "c" });
  const c = check(stale);
  assert.equal(c.status, 1);
  assert.match(c.stdout, /^PASS the leg's record replays on tree/m);
  assert.match(c.stdout, /^FAIL replay on c/m);

  const metal = appLeg({ main: `${APP_C}\n// id<MTLDevice> d = MTLCreateSystemDefaultDevice();\n` });
  const m = check(metal);
  assert.equal(m.status, 0, m.stdout + m.stderr);
  assert.match(m.stdout, /^NOTE reach: ESCAPE HATCH: a hand-written Metal shader or device in main\.c is outside the kit and nothing checks it: .*main\.c:\d+: MTLDevice/m);
});

test("check-tracer-mac does not take a package's main.c for the app's, and names a threaded app's threads", () => {
  const l = appLeg({ main: `${APP_C}\n#include <pthread.h>\nvoid *w(void *a) { return a; }\nvoid f(void) { pthread_t t; pthread_create(&t, 0, w, 0); }\n` });
  const r = check(l);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /^NOTE reach: CPU threads: app\/main\.c:\d+: pthread_create/m);
  assert.doesNotMatch(r.stdout, /packages/);
});

test("check.sh takes a macapp leg through the app's steps and not the page's", () => {
  const l = appLeg();
  const r = spawnSync("bash", [join(dir, "check.sh"), l.leg], { encoding: "utf8", timeout: 180000 });
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /PASS REPORT\.md exists/);
  assert.match(r.stdout, /PASS the app runs headless/);
  assert.match(r.stdout, /NOTE speed:/);
  assert.doesNotMatch(r.stdout, /page\.html|headless load|console/);
  assert.match(r.stdout, /^RESULT: \d+\/\d+ steps passed/m);
  assert.ok(existsSync(join(l.run, "check.txt")));
});

test("ownSource is main.c and a leg's own .m, .mm and .metal files, not the exported platform_*.m (which hold dispatch_async themselves)", () => {
  const files = ["app/main.c", "app/platform_macos.m", "app/platform_macos_panel.m", "app/shader.metal", "app/mine.m", "app/marbles.c"];
  assert.deepEqual(ownSource(files), ["app/main.c", "app/shader.metal", "app/mine.m"]);
});

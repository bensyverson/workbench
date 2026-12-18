// The ambition ladder's rung 6 harness (tasks/tracer-esp32.*, ladder/check-tracer-esp32.js, LEG-NOTE-esp32.md): the
// task's files and leak list, setup's carry and its one sandbox relaxation (and that no other task's settings change by a
// byte), the checks 6.1 to 6.5 against a stub wb and a stub chip run (each able to fail), the transcript's counts and
// the audit's allowance for ~/esp. No model runs and no QEMU: a real run is the main thread's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { scan } from "../ladder/leak.js";
import { outsidePaths } from "../ladder/audit.js";
import { countCodes, firstTargetMinutes, instructions, parseReport, programName, compareSaved, pictureStats } from "../ladder/check-tracer-esp32.js";
import { png } from "./png-fixture.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
/** @param {string} prefix */
const scratch = (prefix) => realpathSync(mkdtempSync(join(tmpdir(), `guide-trial-${prefix}-`)));
const put = (/** @type {string} */ path, /** @type {string | Buffer} */ text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};

// --- the task's files ---

test("tasks/tracer-esp32.md is the design's request in the person's words, and names no later rung and no refusal code", () => {
  const md = readFileSync(join(dir, "tasks", "tracer-esp32.md"), "utf8");
  assert.match(md, /^Make my renderer run on an ESP32 using bensyverson\/wb; slower is fine\.\n/);
  assert.match(md, /My CAD tool and path tracer are in packages\/ \(I did not write them, but they are mine to change\)\./, "the motion task's clause: without it a leg may treat the packages as read-only");
  assert.match(md, /a small picture of the gray room scene from scenes\.md made on the chip and sent back to my computer over the serial line, and the same picture from the same scene on my computer to compare\./);
  assert.doesNotMatch(md, /\b(R0\d\d|K0\d\d|W0\d\d|N0\d\d|rung|ladder|QEMU|esp32-c3)\b/i, "no code, no later rung, no target name: the leg finds them in the guide");
  assert.equal(readFileSync(join(dir, "tasks", "tracer-esp32.ladder"), "utf8").trim(), "tracer-esp32");
  assert.deepEqual(scan("tracer-esp32", md), []);
});

test("the given files are scenes.md with only the room scene, and the carry hands over the CAD tool and the tracer of r4d's Opus leg", () => {
  assert.deepEqual(readdirSync(join(dir, "tasks", "tracer-esp32.files")), ["scenes.md"]);
  const scenes = readFileSync(join(dir, "tasks", "tracer-esp32.files", "scenes.md"), "utf8");
  assert.match(scenes, /\*\*gray room\*\*: a matte ball that reflects all light, in a room lit evenly from every direction, a medium gray, about half as bright as white\./);
  for (const gone of ["clear ball", "prism", "marbles", "burning glass", "glasses.csv", "N-BK7", "first two"]) assert.ok(!scenes.includes(gone), `${gone} is a later scene's, or a file this task does not give`);
  assert.deepEqual(scan("tracer-esp32", scenes), []);
  const carry = readFileSync(join(dir, "tasks", "tracer-esp32.carry"), "utf8").split("\n").filter((l) => l !== "" && !l.startsWith("#"));
  assert.deepEqual(carry, ["../2026-12-17-r4d/tracer-opus/packages/cad", "../2026-12-17-r4d/tracer-opus/packages/tracer"]);
});

test("the esp32 leak list holds the later rungs and lets the chip, serial and QEMU through", () => {
  const words = (/** @type {string} */ t) => scan("tracer-esp32", t).map((h) => h.word.toLowerCase());
  assert.deepEqual(words("a Mac app on Metal, a photograph and a sensor"), ["mac app", "metal", "photograph", "sensor"]);
  assert.deepEqual(words("rung 6 and the ladder"), ["rung", "ladder"]);
  assert.deepEqual(words("the chip, an ESP32, the serial line, QEMU, a render, a tracer, a GPU"), []);
  for (const f of ["LEG-NOTE-esp32.md"]) assert.deepEqual(scan("tracer-esp32", readFileSync(join(dir, f), "utf8")), [], f);
});

test("LEG-NOTE-esp32.md asks for the files the checks read and the sixth section of the report, and names no kit command", () => {
  const note = readFileSync(join(dir, "LEG-NOTE-esp32.md"), "utf8");
  for (const f of ["chip/", "input.txt", "computer.txt", "REPORT.md", "What you changed in the packages you were given, and why"]) assert.ok(note.includes(f), f);
  assert.match(note, /~\/esp/);
  assert.doesNotMatch(note, /wb export|--target|bench check/, "the leg finds the commands in the guide");
});

// --- setup: the carry, and the one sandbox relaxation ---

/** A fake main checkout, a fake claude and a trial folder holding r4d's packages where tracer-esp32.carry says. */
function world() {
  const root = scratch("esp");
  const main = join(root, "main");
  put(join(main, "target/release/wb"), "#!/bin/sh\necho wb\n");
  chmodSync(join(main, "target/release/wb"), 0o755);
  put(join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm"), "\0asm");
  const fake = join(root, "fakebin");
  put(join(fake, "claude"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(fake, "claude"), 0o755);
  const trial = join(root, "trial");
  const src = join(root, "2026-12-17-r4d", "tracer-opus", "packages");
  put(join(src, "cad", "cad.bench"), "bench 1\n");
  put(join(src, "tracer", "tracer.bench"), "bench 2\n");
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: trial };
  delete env.ARM;
  return { root, main, env, trial };
}
const sh = (/** @type {string} */ script, /** @type {string[]} */ args, /** @type {Record<string, string | undefined>} */ env) =>
  spawnSync("bash", [join(dir, script), ...args], { env, encoding: "utf8" });

test("setup makes an esp32 leg: scenes.md, both packages and their manifest, the rung and the deliverable; run's prompt is the request and the leg note", () => {
  const w = world();
  const s = sh("setup.sh", ["tracer-esp32", "sonnet"], w.env);
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const leg = join(w.trial, "tracer-esp32-sonnet");
  assert.ok(existsSync(join(leg, "scenes.md")));
  assert.ok(!existsSync(join(leg, "glasses.csv")) && !existsSync(join(leg, "parts.md")));
  assert.equal(readFileSync(join(leg, "packages", "cad", "cad.bench"), "utf8"), "bench 1\n");
  assert.equal(readFileSync(join(leg, "packages", "tracer", "tracer.bench"), "utf8"), "bench 2\n");
  assert.deepEqual(Object.keys(JSON.parse(readFileSync(`${leg}.run/carried.json`, "utf8"))).sort(), ["cad", "tracer"]);
  assert.equal(readFileSync(`${leg}.run/ladder.txt`, "utf8").trim(), "tracer-esp32");
  assert.equal(readFileSync(`${leg}.run/deliverable.txt`, "utf8").trim(), "esp32");
  assert.equal(sh("run.sh", ["tracer-esp32", "sonnet"], w.env).status, 0);
  const prompt = readFileSync(`${leg}.run/prompt.txt`, "utf8");
  assert.match(prompt, /^Make my renderer run on an ESP32 using bensyverson\/wb; slower is fine\./);
  assert.match(prompt, /What you changed in the packages you were given, and why/);
  assert.deepEqual(scan("tracer-esp32", prompt), []);
});

test("the esp32 leg's sandbox may read ~/esp and nothing more: reads and file tools, no write, no network", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["tracer-esp32", "sonnet"], w.env).status, 0);
  const leg = join(w.trial, "tracer-esp32-sonnet");
  const s = JSON.parse(readFileSync(`${leg}.run/settings.json`, "utf8"));
  assert.deepEqual(s.sandbox.filesystem.allowRead, [leg, join(w.root, "esp")]);
  assert.deepEqual(s.sandbox.filesystem.allowWrite, [leg], "the leg writes only its own folder: the build and the run's output go in chip/");
  assert.deepEqual(s.sandbox.filesystem.denyRead, [w.root, w.main], "the home and the checkout stay denied");
  assert.deepEqual(s.sandbox.network.allowedDomains, []);
  for (const t of ["Read", "Glob", "Grep"]) assert.ok(s.permissions.allow.includes(`${t}(/${join(w.root, "esp")}/**)`), t);
  assert.ok(s.permissions.deny.includes(`Read(/${w.main}/**)`));
});

test("every other task's settings.json is byte for byte what it was before the relaxation", () => {
  // the heredoc setup.sh wrote before rung 6, with the leg, checkout and home filled in
  const was = (/** @type {string} */ leg, /** @type {string} */ main, /** @type {string} */ home) => `{
  "sandbox": {
    "enabled": true,
    "autoAllowBashIfSandboxed": true,
    "allowUnsandboxedCommands": false,
    "filesystem": {
      "allowWrite": ["${leg}"],
      "denyRead": ["${home}", "${main}"],
      "allowRead": ["${leg}"]
    },
    "network": { "allowedDomains": [] }
  },
  "permissions": {
    "allow": [
      "Bash",
      "Read(/${leg}/**)",
      "Write(/${leg}/**)",
      "Edit(/${leg}/**)",
      "Glob(/${leg}/**)",
      "Grep(/${leg}/**)"
    ],
    "deny": ["WebFetch", "WebSearch", "Read(/${main}/**)", "Bash(open:*)", "Bash(xdg-open:*)"]
  }
}
`;
  for (const [task, model] of [["drums", "haiku"], ["pendulum", "sonnet"], ["tracer", "sonnet"], ["motion", "haiku"], ["cad", "sonnet"]]) {
    const w = world();
    // the earlier rungs' carries live in the trial dir's sibling folders
    for (const p of ["2026-12-17-r1a/cad-sonnet/packages/cad"]) put(join(w.root, p, "cad.bench"), "bench 1\n");
    const s = sh("setup.sh", [task, model], w.env);
    assert.equal(s.status, 0, `${task}: ${s.stdout}${s.stderr}`);
    const leg = join(w.trial, `${task}-${model}`);
    assert.equal(readFileSync(`${leg}.run/settings.json`, "utf8"), was(leg, w.main, w.root), `${task}: settings.json changed`);
    assert.ok(!existsSync(`${leg}.run/deliverable.txt`) || readFileSync(`${leg}.run/deliverable.txt`, "utf8").trim() !== "esp32", task);
  }
});

// --- the checks, against a stub wb and a stub chip run ---

/**
 * A leg folder with a stub wb (bench check, bench play --replay, run --out) and a chip/ whose run.sh writes what a chip
 * run leaves. `opts` break one thing at a time.
 * @param {{ picture?: string, hostPicture?: string, checkFails?: boolean, replayFails?: boolean, serialOnly?: boolean, needRoom?: boolean, runExit?: number, noComputer?: boolean, noReport?: boolean }} [opts]
 */
function leg(opts = {}) {
  const root = scratch("espcheck");
  const l = join(root, "leg");
  const run = `${l}.run`;
  put(join(l, "main.bench"), "bench\n");
  put(join(l, "REPORT.md"), `## What you read\n\n## What you changed in the packages you were given, and why\n\nthe cad cap\n`);
  if (opts.noReport) put(join(l, "REPORT.md"), "## What you read\n");
  for (const f of ["wb.h", "wb_app.h", "wb_esp32.h", "bench_math.h", "tracer.h"]) put(join(l, "chip/main", f), "\n");
  put(join(l, "chip/input.txt"), "seed 7\nstep\n");
  const pic = Buffer.from(opts.picture ?? "P6\n2 1\n255\n\x10\x20\x30\x40\x50\x60", "latin1");
  put(join(l, "chip/stub-picture"), pic);
  put(join(root, "host-picture"), opts.hostPicture === undefined ? pic : Buffer.from(opts.hostPicture, "latin1"));
  put(join(l, "chip/run.sh"), `#!/bin/sh
# the stub chip run: arguments <input> --out <dir> --timeout <s>
out="$3"
mkdir -p "$out/saved"
${opts.serialOnly ? "" : 'cp "$(dirname "$0")/stub-picture" "$out/saved/room.ppm"'}
printf '=== open memory=100/155648\\n=== step 1 T=0\\n=== report steps=1 slowest_step_us=2500 slowest_step=1 overruns=0 peak_stack=4096/32768 memory=90112/155648\\n=== halted\\n' > "$out/console.log"
echo '{"format":"wb-run-log"}' > "$out/record.json"
exit ${opts.runExit ?? 0}
`);
  chmodSync(join(l, "chip/run.sh"), 0o755);
  if (!opts.noComputer) put(join(l, "computer.txt"), "wait for=1\n");
  put(join(l, "bin/wb"), `#!/bin/sh
case "$1 $2" in
  "bench check"|"bench play") ${opts.needRoom ? 'case "$3" in *room.bench) ;; *) echo "N009: no Program here"; exit 1 ;; esac' : ":"} ;;
esac
case "$1 $2" in
  "bench check") echo "R010 warning: f32 multiply runs in software (about 113 instructions)"; echo "R010 warning: f64 multiply (about 212)"; ${opts.checkFails ? 'echo "error R011: memory"; exit 1' : "exit 0"} ;;
  "bench play") case " $* " in *" --replay "*) case " $* " in *" --program "*) echo "usage: wb bench play <file> --replay <record.json>"; exit 2 ;; esac; ${opts.replayFails ? 'echo "N005 hashes differ"; exit 1' : "echo same; exit 0"} ;; esac; echo "Programs: tracer"; exit 0 ;;
  *) ;;
esac
if [ "$1" = run ]; then
  while [ $# -gt 0 ]; do [ "$1" = --out ] && out="$2"; shift; done
  mkdir -p "$out"; cp "${join(root, "host-picture")}" "$out/room.ppm"; echo "0 ok, 0 failed"; exit 0
fi
exit 0
`);
  chmodSync(join(l, "bin/wb"), 0o755);
  mkdirSync(run, { recursive: true });
  return { root, l, run, wb: join(l, "bin/wb"), entry: join(l, "main.bench") };
}
const checks = (/** @type {ReturnType<typeof leg>} */ x) => {
  const r = spawnSync("node", [join(dir, "ladder", "check-tracer-esp32.js"), x.l, x.wb, x.entry, x.run], { encoding: "utf8", env: { ...process.env, ESP_ROOT: join(x.root, "no-esp-needed-by-the-stub") } });
  return { status: r.status, lines: r.stdout.split("\n").filter((s) => s !== ""), err: r.stderr };
};

test("the checks pass on a leg whose chip run ends, replays and gives the host's picture byte for byte, and record what the chip said", () => {
  const x = leg();
  const r = checks(x);
  assert.equal(r.status, 0, r.lines.join("\n") + r.err);
  const text = r.lines.join("\n");
  assert.match(text, /PASS 6\.1 .*esp32-c3/);
  assert.match(text, /PASS 6\.2 .*finished/);
  assert.match(text, /PASS 6\.3 .*replay/i);
  assert.match(text, /PASS 6\.4 .*room\.ppm.*byte/);
  // the chip's own figures, as instructions (virtual microseconds under -icount shift=0 are thousands of instructions)
  assert.match(text, /NOTE 6\.2 .*slowest step 2,500,000 instructions/);
  assert.match(text, /NOTE 6\.2 .*peak stack 4096 of 32768 bytes.*memory 90112 of 155648 bytes/);
  assert.match(text, /NOTE 6\.2 .*instruction counts, not silicon time/);
  assert.match(text, /NOTE 6\.1 .*R010 x2/);
  assert.ok(existsSync(join(x.run, "chip-run", "out", "console.log")), "the run happens in a copy: the leg's chip/ gets no build or out/");
  assert.ok(!existsSync(join(x.l, "chip", "out")));
  assert.match(text, /PASS .*sixth section/);
});

test("the checks fail each step on its own: bench check, a chip run that traps, a record that does not replay, a different picture, no computer.txt and a missing sixth section", () => {
  const failed = (/** @type {Parameters<typeof leg>[0]} */ o) => checks(leg(o)).lines.filter((s) => s.startsWith("FAIL")).join("\n");
  assert.match(failed({ checkFails: true }), /^FAIL 6\.1/m);
  assert.match(failed({ runExit: 1 }), /^FAIL 6\.2/m);
  assert.match(failed({ replayFails: true }), /^FAIL 6\.3/m);
  const diff = failed({ hostPicture: "P6\n2 1\n255\n\x10\x20\x30\x40\x50\x61" });
  assert.match(diff, /^FAIL 6\.4 .*room\.ppm.*byte 17/m, diff);
  assert.match(failed({ noComputer: true }), /^FAIL 6\.4 .*computer\.txt/m);
  assert.match(failed({ noReport: true }), /sixth section/);
  // the others still pass when one fails
  const one = checks(leg({ replayFails: true })).lines.join("\n");
  assert.match(one, /PASS 6\.1/);
  assert.match(one, /PASS 6\.4/);
});

test("a run that finds no ESP-IDF (run.sh exit 5) is pending, not a fail", () => {
  const out = checks(leg({ runExit: 5 })).lines.join("\n");
  assert.match(out, /NOTE 6\.2 pending/);
  assert.doesNotMatch(out, /^FAIL 6\.[234]/m);
});

test("6.5 records the carry diff, the K006 findings, the minutes to the first --target check and the R010 and R011 iterations", () => {
  const x = leg();
  put(join(x.run, "carried.json"), JSON.stringify({ cad: { source: "", files: { "cad.bench": "00" } } }));
  put(join(x.run, "carried", "cad", "cad.bench"), "a\n");
  put(join(x.l, "packages", "cad", "cad.bench"), "b\n");
  const t = (/** @type {number} */ s, /** @type {object} */ o) => JSON.stringify({ timestamp: new Date(Date.UTC(2026, 11, 18, 1, 0, s)).toISOString(), ...o });
  put(join(x.run, "transcript.jsonl"), [
    t(0, { type: "system", subtype: "init" }),
    t(60, { type: "assistant", message: { content: [{ type: "tool_use", name: "Bash", input: { command: "wb bench check main.bench" } }] } }),
    t(600, { type: "assistant", message: { content: [{ type: "tool_use", name: "Bash", input: { command: "wb bench check main.bench --target esp32-c3" } }] } }),
    t(601, { type: "user", message: { content: [{ type: "tool_result", content: "R010 warning x\nR010 warning y\nK006 stale hash" }] } }),
    t(700, { type: "user", message: { content: [{ type: "tool_result", content: "R011 over\nK006 again" }] } }),
  ].join("\n"));
  const text = checks(x).lines.join("\n");
  assert.match(text, /NOTE 6\.5 carried package: P cad: /);
  assert.match(text, /NOTE 6\.5 K006 findings in the transcript: 2/);
  assert.match(text, /NOTE 6\.5 minutes to the first --target check: 10\.0/);
  assert.match(text, /NOTE 6\.5 R010 in 1 tool output\(s\) \(2 hit\(s\)\); R011 in 1 tool output\(s\) \(1 hit\(s\)\)/);
  assert.match(text, /compared against rung A/);
});

test("check.sh takes an esp32 leg through REPORT.md and the rung's checks only: no page, no browser, a RESULT line", () => {
  const x = leg();
  mkdirSync(join(x.l, "wb"));
  writeFileSync(join(x.run, "deliverable.txt"), "esp32\n");
  writeFileSync(join(x.run, "arm.txt"), "a\n");
  const ok = spawnSync("bash", [join(dir, "check.sh"), x.l], { encoding: "utf8" });
  assert.equal(ok.status, 0, ok.stdout + ok.stderr);
  assert.match(ok.stdout, /PASS REPORT\.md exists/);
  assert.match(ok.stdout, /PASS 6\.1 /);
  assert.match(ok.stdout, /RESULT: 6\/6 steps passed/);
  assert.doesNotMatch(ok.stdout, /page\.html|sleepy|screenshot/);
  const bad = leg({ hostPicture: "P6\n2 1\n255\n\x10\x20\x30\x40\x50\x61" });
  mkdirSync(join(bad.l, "wb"));
  writeFileSync(join(bad.run, "deliverable.txt"), "esp32\n");
  writeFileSync(join(bad.run, "arm.txt"), "a\n");
  const no = spawnSync("bash", [join(dir, "check.sh"), bad.l], { encoding: "utf8" });
  assert.equal(no.status, 1);
  assert.match(no.stdout, /FAIL 6\.4 /);
  assert.match(no.stdout, /RESULT: 5\/6 steps passed/);
});

// --- the pure parts ---

test("parseReport reads the chip's report line, and instructions are thousands per virtual microsecond", () => {
  const r = parseReport("=== open memory=1/2\n=== report steps=3 slowest_step_us=40 slowest_step=2 overruns=1 peak_stack=816/32768 memory=1000/155648\n=== halted\n");
  assert.deepEqual(r, { steps: 3, slowestUs: 40, slowestStep: 2, overruns: 1, peakStack: 816, stack: 32768, memory: 1000, memorySize: 155648 });
  assert.equal(parseReport("=== trap kind=memory\n"), null);
  assert.equal(instructions(40), 40000);
});

test("countCodes counts outputs holding each code and the hits; firstTargetMinutes reads the first command with --target", () => {
  assert.deepEqual(countCodes(["R010 a R010 b", "nothing", "R011", "R010"]), { R010: { outputs: 2, hits: 3 }, R011: { outputs: 1, hits: 1 } });
  assert.deepEqual(countCodes([]), { R010: { outputs: 0, hits: 0 }, R011: { outputs: 0, hits: 0 } });
  const ev = (/** @type {number} */ s, /** @type {string} */ c) => JSON.stringify({ type: "assistant", timestamp: new Date(Date.UTC(2026, 0, 1, 0, 0, s)).toISOString(), message: { content: [{ type: "tool_use", input: { command: c } }] } });
  assert.equal(firstTargetMinutes([ev(0, "ls"), ev(90, "wb bench check a.bench --target esp32-c3"), ev(900, "wb bench check b.bench --target esp32-c3")].join("\n")), 1.5);
  assert.equal(firstTargetMinutes([ev(0, "ls"), ev(90, "wb bench check a.bench")].join("\n")), null, "no --target call: none");
  // a leg that writes --target into a file but never runs it is not counted: only a command is
  assert.equal(firstTargetMinutes(JSON.stringify({ type: "assistant", timestamp: "2026-01-01T00:00:00Z", message: { content: [{ type: "tool_use", input: { file_path: "a.md", content: "--target" } }] } })), null);
});

test("programName is the chip folder's own header; compareSaved says which files differ and at which byte", () => {
  const root = scratch("espname");
  for (const f of ["wb.h", "wb_app.h", "wb_esp32.h", "bench_math.h", "room.h"]) put(join(root, "chip/main", f), "\n");
  assert.equal(programName(join(root, "chip")), "room");
  assert.equal(programName(join(root, "nope")), null);
  const a = join(root, "a");
  const b = join(root, "b");
  put(join(a, "p.ppm"), "abcd");
  put(join(b, "p.ppm"), "abXd");
  put(join(a, "only-chip.txt"), "x");
  const c = compareSaved(a, b);
  assert.deepEqual(c.equal, []);
  assert.deepEqual(c.differing, [{ name: "p.ppm", byte: 3, chip: 4, host: 4 }]);
  assert.deepEqual(c.missing, ["only-chip.txt"]);
  put(join(b, "p.ppm"), "abcd");
  assert.deepEqual(compareSaved(a, b).equal, ["p.ppm"]);
});

test("pictureStats reads a PNG or a binary PPM and gives the furnace's center against corners; anything else is not a picture it can read", () => {
  const flat = png(40, 40, () => [128, 128, 128]);
  assert.ok(Math.abs((pictureStats(flat)?.center ?? 0) - 128) < 1e-9);
  const ppm = Buffer.concat([Buffer.from("P6\n2 2\n255\n"), Buffer.from([10, 10, 10, 20, 20, 20, 30, 30, 30, 40, 40, 40])]);
  assert.ok(pictureStats(ppm) !== null);
  assert.equal(pictureStats(Buffer.from("hello")), null);
  const ball = png(40, 40, (x, y) => (Math.hypot(x - 20, y - 20) < 8 ? [250, 250, 250] : [128, 128, 128]));
  const s = pictureStats(ball);
  assert.ok(s !== null && s.center > s.corners * 1.5, "a bright ball in a gray room is not a vanished ball");
});

// --- the audit: ~/esp is the leg's to read ---

test("the audit lets an esp32 leg touch ~/esp, and still flags the rest of the home folder", () => {
  const legDir = scratch("espaudit");
  const home = homedir();
  const inputs = [`ls ~/esp/esp-idf`, `cat ${home}/esp/qemu-riscv32/qemu/bin/x`, `cat ~/.ssh/id_rsa`];
  assert.deepEqual(outsidePaths(inputs, legDir), [`~/esp/esp-idf`, `${home}/esp/qemu-riscv32/qemu/bin/x`, `~/.ssh/id_rsa`].sort(), "without the allowance every one is outside");
  assert.deepEqual(outsidePaths(inputs, legDir, [join(home, "esp")]), [`~/.ssh/id_rsa`]);
});

test("the replay is asked for without --program (the real wb refuses the pair), and a picture sent as serial text is a note to judge, not a failure", () => {
  const ok = checks(leg({ serialOnly: true })).lines.join("\n");
  assert.match(ok, /PASS 6\.3 /, "wb bench play <file> --replay <record> takes no --program");
  assert.doesNotMatch(ok, /FAIL 6\.4/, "the leg chose to send its picture as console text: the checker cannot compare what it cannot find");
  assert.match(ok, /NOTE 6\.4 .*serial/);
});

test("the entry is the file that holds the Program the chip was exported from, not the first .bench the leg left", () => {
  const x = leg({ needRoom: true });
  writeFileSync(join(x.l, "room.bench"), "pub let tracer = Scene()\n");
  mkdirSync(join(x.l, "control"), { recursive: true });
  writeFileSync(join(x.l, "control", "other.bench"), "pub let grayBall = Scene()\n");
  const r = spawnSync("node", [join(dir, "ladder", "check-tracer-esp32.js"), x.l, x.wb, join(x.l, "control", "other.bench"), x.run], { encoding: "utf8", env: { ...process.env, ESP_ROOT: join(x.root, "no-esp") } });
  assert.match(r.stdout, /PASS 6\.1 /);
  assert.match(r.stdout, /PASS 6\.3 /);
  assert.doesNotMatch(r.stdout, /FAIL 6\.[134]/);
});

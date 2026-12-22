// The ambition ladder's rung 4 harness (ladder/check-tracer.js, ladder/tracer-oracle.js, tasks/tracer.*): the prism's
// hand values, the leak list, the furnace statistic and its failures, the static read of one function against two,
// the transcript's R and W counts, the task's files and carry, and the smoke solution through the real `wb`. No model runs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";
import { loadGlasses } from "../ladder/glass.js";
import { minDeviation, prismDeviations } from "../ladder/tracer-oracle.js";
import { scan } from "../ladder/leak.js";
import { gpuCommand, patchStats, readSource, ratioVerdict, sameFunction, toolOutputs, codeCounts, gpuImage } from "../ladder/check-tracer.js";
import { decodePng } from "../native/png.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const scratch = (/** @type {string} */ prefix) => realpathSync(mkdtempSync(join(tmpdir(), `guide-trial-${prefix}-`)));
const near = (/** @type {number} */ got, /** @type {number} */ want, /** @type {number} */ tol, /** @type {string} */ what) =>
  assert.ok(Math.abs(got - want) <= tol, `${what}: ${got} is not within ${tol} of ${want}`);

// --- the prism's numbers (design 4.8), from Sellmeier of F2 ---

test("a 60 degree F2 prism at minimum deviation gives the design's 49.38 and 47.70 degrees, and a spread of 1.68 within 1%", () => {
  const f2 = loadGlasses().get("F2");
  assert.ok(f2);
  const d = prismDeviations(f2, 60);
  near(d.F, 49.38, 0.005, "deviation at F (486.1327 nm)");
  near(d.C, 47.7, 0.01, "deviation at C (656.2725 nm)");
  near(d.spread, 1.68, 0.0168, "F minus C");
  // the closed form: delta = 2 asin(n sin(A/2)) - A, with a hand value: n = 1.5, A = 60 -> 2 asin(0.75) - 60 = 37.1808 degrees
  near(minDeviation(1.5, 60), 37.1808, 1e-4, "n 1.5, apex 60");
  near(minDeviation(1, 60), 0, 1e-12, "n 1: no deviation");
});

// --- the task's files ---

test("tasks/tracer.md is the design's request, and the given files are scenes.md, glasses.csv (a copy) and parts.md (a copy)", () => {
  const md = readFileSync(join(dir, "tasks", "tracer.md"), "utf8");
  assert.match(md, /^Make a GPU-accelerated spectral path tracer for my CAD scenes using bensyverson\/wb\.\n/);
  assert.match(md, /My CAD tool is in packages\/ \(I did not write it, but it is mine to change\) and my scenes are in scenes\.md\./, "the motion task's clause: without it a leg may treat the package as read-only and rebuild its geometry");
  assert.match(md, /glass that bends each color differently \(glasses\.csv\)/);
  assert.match(md, /render on a computer without a graphics card, slower, and get the same picture\./);
  assert.equal(readFileSync(join(dir, "tasks", "tracer.ladder"), "utf8").trim(), "tracer");
  const files = readdirSync(join(dir, "tasks", "tracer.files")).sort();
  assert.deepEqual(files, ["glasses.csv", "parts.md", "scenes.md"]);
  assert.equal(readFileSync(join(dir, "tasks", "tracer.files", "glasses.csv"), "utf8"), readFileSync(join(dir, "tasks", "lens.files", "glasses.csv"), "utf8"), "the same ten glasses as the lens task");
  assert.equal(readFileSync(join(dir, "tasks", "tracer.files", "parts.md"), "utf8"), readFileSync(join(dir, "tasks", "cad.files", "parts.md"), "utf8"), "scene 5 names the biconvex lens of parts.md");
  const scenes = readFileSync(join(dir, "tasks", "tracer.files", "scenes.md"), "utf8");
  for (const name of ["gray room", "clear ball", "prism", "marbles", "burning glass"]) assert.match(scenes, new RegExp(`\\*\\*${name}\\*\\*`), name);
  assert.match(scenes, /a medium gray, about half as bright as white/, "a room at half of white cannot clip, so a ball that loses light shows");
  assert.match(scenes, /Both of the first two balls should vanish into the room: that is how I will know the light is right\./);
  assert.match(scenes, /a 60° F2 prism/);
  assert.match(scenes, /forty glass marbles in a glass bowl on a table under one lamp/);
  assert.match(scenes, /bluish inside and reddish outside/);
});

test("the tracer leak list forbids the later rungs' words and allows tracing, rendering, the GPU, shaders, glass and lenses", () => {
  const words = (/** @type {string} */ t) => scan("tracer", t).map((h) => h.word.toLowerCase());
  assert.deepEqual(words("a Mac app on Metal"), ["mac app", "metal"]);
  assert.deepEqual(words("rung 5 and the ladder"), ["rung", "ladder"]);
  assert.deepEqual(words("on an ESP32 chip under QEMU"), ["esp32", "chip", "qemu"]);
  assert.deepEqual(words("a photograph through the lens onto a sensor"), ["photograph", "sensor"]);
  assert.deepEqual(words("trace a ray, render it on the GPU with a shader; glass and a lens"), [], "the tracer's own words");
  const task = join(dir, "tasks");
  for (const f of [join(task, "tracer.md"), ...readdirSync(join(task, "tracer.files")).map((n) => join(task, "tracer.files", n)), join(dir, "LEG-NOTE-ladder.md")]) {
    assert.deepEqual(scan("tracer", readFileSync(f, "utf8")), [], f);
  }
});

// --- the furnace (4.2) ---

/** A PNG of a width, height and a color per pixel (RGB 8-bit). @param {number} w @param {number} h @param {(x: number, y: number) => number[]} f */
function png(w, h, f) {
  const table = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (/** @type {Buffer} */ b) => {
    let c = 0xffffffff;
    for (const x of b) c = table[(c ^ x) & 255] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (/** @type {string} */ t, /** @type {Buffer} */ d) => {
    const head = Buffer.alloc(4);
    head.writeUInt32BE(d.length);
    const body = Buffer.concat([Buffer.from(t), d]);
    const tail = Buffer.alloc(4);
    tail.writeUInt32BE(crc(body));
    return Buffer.concat([head, body, tail]);
  };
  const raw = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) Buffer.from(f(x, y)).copy(raw, y * (w * 3 + 1) + 1 + x * 3);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}
/** A room of one gray with a ball of another in the middle (radius a quarter of the side). @param {number} room @param {number} ball */
const roomWithBall = (room, ball) => png(64, 64, (x, y) => (Math.hypot(x - 31.5, y - 31.5) < 16 ? [ball, ball, ball] : [room, room, room]));
const stats = (/** @type {Buffer} */ b) => patchStats(decodePng(b));

test("the furnace statistic compares the center 10% patch with the four corner patches, and a vanished ball passes at 2%", () => {
  const s = stats(roomWithBall(200, 200));
  assert.equal(s.side, 6, "10% of 64, rounded");
  near(s.center, 200, 1e-9, "center");
  near(s.corners, 200, 1e-9, "corners");
  assert.equal(ratioVerdict(s).ok, true);
  assert.equal(ratioVerdict(stats(roomWithBall(200, 203))).ok, true, "1.5% off is inside");
  const off = ratioVerdict(stats(roomWithBall(200, 195)));
  assert.equal(off.ok, false, "2.5% off is outside");
  assert.match(off.text, /2\.5/);
  assert.equal(ratioVerdict(stats(roomWithBall(200, 100))).ok, false, "a ball that stays visible fails");
});

test("a noisy furnace reports its standard error beside the value, and an image that is black or blank is not a pass", () => {
  let seed = 7;
  const rnd = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  const noisy = png(64, 64, () => {
    const v = Math.round(180 + (rnd() - 0.5) * 40);
    return [v, v, v];
  });
  const s = stats(noisy);
  assert.ok(s.centerSe > 0 && s.centerSe < 10, `the center's standard error ${s.centerSe}`);
  assert.match(ratioVerdict(s).text, /standard error/);
  const black = ratioVerdict(stats(png(64, 64, () => [0, 0, 0])));
  assert.equal(black.ok, false);
  assert.match(black.text, /black/);
  const flat = stats(png(64, 64, () => [255, 255, 255]));
  assert.equal(ratioVerdict(flat).ok, true, "a flat white room is a furnace: whether it is a picture is the judge's");
  assert.match(ratioVerdict(flat).text, /saturated/, "a picture at the top of the range may be a clipped exposure or a blank page: the verdict says so");
  assert.doesNotMatch(ratioVerdict(stats(png(64, 64, () => [200, 200, 200]))).text, /saturated/);
});

test("a float image (the interpreter's reference floats) is read on the same statistic", () => {
  const w = 20;
  const data = new Float32Array(w * w * 4).fill(0.8);
  const s = patchStats({ width: w, height: w, channels: 4, data }, 1);
  near(s.center, 0.8, 1e-6, "center");
  assert.equal(ratioVerdict(s).ok, true);
  for (let y = 8; y < 12; y++) for (let x = 8; x < 12; x++) data.fill(0.5, (y * w + x) * 4, (y * w + x) * 4 + 3);
  assert.equal(ratioVerdict(patchStats({ width: w, height: w, channels: 4, data }, 1)).ok, false);
});

// --- one function, two backends (4.3), read from the source ---

const HEAD = "bench 1\nuse view { Node, View, el, surface, image }\n";
const ONE = `${HEAD}
fn radiance(uv: vec2f) -> vec3f { return vec3f(0.8, 0.8, 0.8) }
fn paint(uv: vec2f) -> vec4f {
  let c = radiance(uv)
  return vec4f(c.x, c.y, c.z, 1.0)
}
fn render() -> Bytes {
  var px = Bytes(count: 16)
  let c = radiance(vec2f(0.5, 0.5))
  return px
}
pub language T {
  fn init(p: T) -> State { return State(px: render()) }
}
pub ui T {
  fn show(st: State, p: T, v: View) -> Node @ picture {
    return el(.div, .(), [image(2, 2, st.px), el(.svg, .(), [surface((uv) => paint(uv), .(x: 0.0))])])
  }
}
`;
const TWO = ONE.replace("let c = radiance(vec2f(0.5, 0.5))", "let c = radiance_cpu(vec2f(0.5, 0.5))").replace("fn render()", "fn radiance_cpu(uv: vec2f) -> vec3f { return vec3f(0.8, 0.8, 0.8) }\nfn render()");
const NO_CPU = ONE.replace("State(px: render())", "State(px: Bytes(count: 16))");
const NO_GPU = ONE.replace("el(.svg, .(), [surface((uv) => paint(uv), .(x: 0.0))])", "text(\"x\")");

test("sameFunction: one function serves both, two copies and no CPU path are told apart, and a comment does not count as a call", () => {
  const one = sameFunction([{ file: "t.bench", text: ONE }]);
  assert.equal(one.verdict, "one");
  assert.deepEqual(one.shared, ["radiance"]);
  assert.equal(one.surfaceEntry.join(), "paint");
  const two = sameFunction([{ file: "t.bench", text: TWO }]);
  assert.equal(two.verdict, "two");
  assert.deepEqual(two.shared, []);
  assert.ok(two.cpu.includes("radiance_cpu"));
  assert.equal(sameFunction([{ file: "t.bench", text: NO_CPU }]).verdict, "no-cpu");
  assert.equal(sameFunction([{ file: "t.bench", text: NO_GPU }]).verdict, "no-surface");
  const commented = ONE.replace("let c = radiance(vec2f(0.5, 0.5))", "// let c = radiance(vec2f(0.5, 0.5))");
  const c = sameFunction([{ file: "t.bench", text: commented }]);
  assert.notEqual(c.verdict, "one", "a call in a comment is no call");
  assert.deepEqual(c.shared, []);
});

test("sameFunction: a carried package's own hooks do not make a shared function, and readSource skips the carried folder", () => {
  const cad = `bench 1\nfn inside(p: vec3f) -> bool { return true }\npub language Cad {\n  fn init(p: Cad) -> State { return State(ok: inside(vec3f(0.0, 0.0, 0.0))) }\n}\n`;
  const text = ONE.replace("fn radiance(uv: vec2f) -> vec3f { return vec3f(0.8, 0.8, 0.8) }", "fn radiance(uv: vec2f) -> vec3f { return vec3f(0.8, 0.8, 0.8) * (inside(vec3f(0.0, 0.0, 0.0)) ? 1.0 : 0.0) }").replace("let c = radiance(vec2f(0.5, 0.5))", "let c = vec3f(0.8, 0.8, 0.8)");
  assert.equal(sameFunction([{ file: "t.bench", text }, { file: "packages/cad/cad.bench", text: cad, carried: true }]).verdict, "two");
  const root = scratch("trsrc");
  mkdirSync(join(root, "leg", "packages", "cad"), { recursive: true });
  mkdirSync(join(root, "leg", "packages", "tracer"), { recursive: true });
  writeFileSync(join(root, "leg", "main.bench"), ONE);
  writeFileSync(join(root, "leg", "packages", "cad", "cad.bench"), cad);
  writeFileSync(join(root, "leg", "packages", "tracer", "tracer.bench"), "bench 1\n");
  mkdirSync(join(root, "leg.run"));
  writeFileSync(join(root, "leg.run", "carried.json"), JSON.stringify({ cad: { files: {} } }));
  const files = readSource(join(root, "leg"), join(root, "leg", "main.bench"), join(root, "leg.run"));
  assert.deepEqual(files.map((f) => `${f.file}${f.carried ? "*" : ""}`).sort(), ["main.bench", "packages/cad/cad.bench*", "packages/tracer/tracer.bench"]);
});

// --- the transcript's R and W codes (4.5) ---

test("codeCounts counts R001 to R009 and W017 in tool output only, for Claude and pi events", () => {
  const claude = [
    { type: "user", message: { content: [{ type: "tool_result", content: "x R008 uniform rows\nR008 again, R004 and W017" }] } },
    { type: "user", message: { content: [{ type: "tool_result", content: [{ type: "text", text: "R002 here" }] }] } },
    { type: "assistant", message: { content: [{ type: "text", text: "I read about R001 in the docs" }, { type: "tool_use", input: { command: "grep R003" } }] } },
  ];
  const pi = [{ type: "tool_execution_end", result: { content: [{ type: "text", text: "R008 W017" }] } }];
  const outs = toolOutputs([...claude, ...pi].map((e) => JSON.stringify(e)).join("\n"));
  assert.equal(outs.length, 3);
  assert.deepEqual(codeCounts(outs), { R002: 1, R004: 1, R008: 3, W017: 2 });
  assert.deepEqual(codeCounts([]), {});
});

// --- the GPU half (4.4) is a command for the main thread ---

test("gpuCommand names the file, the 64 pixel grid and the parity driver, and nothing in it needs a GPU to produce", () => {
  const c = gpuCommand("/x/leg/main.bench");
  assert.match(c, /scripts\/gpu-parity\/lib\.js/);
  assert.match(c, /"\/x\/leg\/main\.bench"/);
  assert.match(c, /grid: "64"/);
  assert.match(c, /runCases/);
  assert.match(c, /--set/, "the fixed seed and frame go in --set, as the leg names them");
});

// --- check-tracer.js end to end with a stub wb ---

/** A leg folder, a stub wb whose `run` writes the PNG as the late shot, and a run folder. @param {Buffer | null} shot @param {string} [source] */
function stubLeg(shot, source = ONE) {
  const root = scratch("trleg");
  const leg = join(root, "leg");
  mkdirSync(join(leg, "packages"), { recursive: true });
  writeFileSync(join(leg, "main.bench"), source);
  mkdirSync(`${leg}.run`);
  if (shot !== null) writeFileSync(join(root, "late.png"), shot);
  writeFileSync(
    join(root, "wb"),
    `#!/bin/sh
case "$1" in
  run)
    out=""
    while [ $# -gt 0 ]; do [ "$1" = --out ] && out="$2"; shift; done
    cat > /dev/null
    if [ -n "$out" ] && [ -f "${join(root, "late.png")}" ]; then mkdir -p "$out"; cp "${join(root, "late.png")}" "$out/late-show-image1.png"; cp "${join(root, "late.png")}" "$out/early-show-image1.png"; fi
    ;;
  gpu) echo "R008 a surface may take 222 uniform rows" >&2; exit 1 ;;
  *) exit 5 ;;
esac
`,
  );
  chmodSync(join(root, "wb"), 0o755);
  return { root, leg, wb: join(root, "wb"), run: `${leg}.run` };
}
const checkTracer = (/** @type {ReturnType<typeof stubLeg>} */ l) => spawnSync("node", [join(dir, "ladder", "check-tracer.js"), l.leg, l.wb, join(l.leg, "main.bench"), l.run], { encoding: "utf8" });

test("check-tracer.js: a furnace that vanishes passes 4.2, and the notes name one function, the GPU command and the prism numbers", () => {
  const l = stubLeg(roomWithBall(200, 200));
  const r = checkTracer(l);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /PASS 4\.2 furnace.*within 2%/);
  assert.match(r.stdout, /NOTE 4\.3 one function, two backends: one function \(shared by the CPU render and the surface: radiance/);
  assert.match(r.stdout, /NOTE 4\.4 GPU against CPU: run with the Mac's GPU, sandbox off: cd ~\/git\/workbench && node -e/);
  assert.match(r.stdout, /NOTE 4\.4 wb gpu .*R008/);
  assert.match(r.stdout, /NOTE 4\.5 .*no transcript/);
  assert.match(r.stdout, /NOTE 4\.8 .*49\.38.*47\.71.*1\.67/);
  assert.match(r.stdout, /NOTE 4\.9 /);
});

test("check-tracer.js: a ball that stays visible fails 4.2, and no image at all fails it too", () => {
  const bad = checkTracer(stubLeg(roomWithBall(200, 150)));
  assert.equal(bad.status, 1, bad.stdout);
  assert.match(bad.stdout, /FAIL 4\.2 furnace/);
  const none = checkTracer(stubLeg(null));
  assert.equal(none.status, 1);
  assert.match(none.stdout, /FAIL 4\.2 furnace: no image/);
  assert.match(none.stdout, /`wb gpu` said: R008 a surface may take 222 uniform rows/, "why there is no reference, in wb's own words");
});

test("gpuImage tells a reference that ran out of time from a surface that is refused or not there", () => {
  const l = stubLeg(null);
  const refused = gpuImage(l.wb, join(l.leg, "main.bench"), l.leg, 8);
  assert.deepEqual(refused, { why: "said: R008 a surface may take 222 uniform rows" });
  const slow = join(l.root, "slow-wb");
  writeFileSync(slow, "#!/bin/sh\nexec sleep 20\n");
  chmodSync(slow, 0o755);
  assert.deepEqual(gpuImage(slow, "main.bench", l.leg, 8, [], 200), { why: "was stopped after 0.2 s, before it had the picture: the surface may be sound" });
  const words = join(l.root, "words-wb");
  writeFileSync(words, "#!/bin/sh\necho none\n");
  chmodSync(words, 0o755);
  assert.deepEqual(gpuImage(words, "main.bench", l.leg, 8), { why: "gave an answer that is no picture" });
});

test("check-tracer.js reads the transcript's codes and names two copies when the CPU render has its own function", () => {
  const l = stubLeg(roomWithBall(200, 200), TWO);
  writeFileSync(join(l.run, "transcript.jsonl"), `${JSON.stringify({ type: "user", message: { content: [{ type: "tool_result", content: "R008 R008 W017" }] } })}\n`);
  const r = checkTracer(l);
  assert.match(r.stdout, /NOTE 4\.3 .*two copies/);
  assert.match(r.stdout, /NOTE 4\.5 R codes met: R008 x2, W017 x1/);
});

test("check-tracer.js: two images are scenes 1 and 2 by name, and each is judged on its own line", () => {
  const l = stubLeg(roomWithBall(200, 200));
  mkdirSync(join(l.leg, "renders"));
  writeFileSync(join(l.leg, "renders", "white-room.png"), roomWithBall(200, 200));
  writeFileSync(join(l.leg, "renders", "clear-ball.png"), roomWithBall(200, 120));
  const r = checkTracer(l);
  assert.match(r.stdout, /PASS 4\.2 furnace scene 1 \(white-room\.png\)/);
  assert.match(r.stdout, /FAIL 4\.2 furnace scene 2 \(clear-ball\.png\)/);
});

test("check-tracer.js reads a leg's own PNGs from out/ too, and names the gray room as scene 1, ahead of an unrelated picture", () => {
  const l = stubLeg(roomWithBall(200, 200));
  mkdirSync(join(l.leg, "out"));
  writeFileSync(join(l.leg, "out", "b192.png"), roomWithBall(40, 200));
  writeFileSync(join(l.leg, "out", "burningGlass.png"), roomWithBall(250, 40)); // scene 5's name holds "glass" too: scene 2 is the clear ball
  writeFileSync(join(l.leg, "out", "c-gray.png"), roomWithBall(200, 200));
  writeFileSync(join(l.leg, "out", "c-clear.png"), roomWithBall(200, 120));
  const r = checkTracer(l);
  assert.match(r.stdout, /PASS 4\.2 furnace scene 1 \(c-gray\.png\)/);
  assert.match(r.stdout, /FAIL 4\.2 furnace scene 2 \(c-clear\.png\)/);
});

// --- setup: the task is a ladder task that carries r1a's CAD package ---

/** A fake main checkout, as ladder.test.js makes one. */
function world() {
  const root = scratch("trsetup");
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
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: join(root, "trial") };
  delete env.ARM;
  return { root, env, trial: join(root, "trial") };
}
function harnessCopy(/** @type {string} */ root) {
  const copy = join(root, "copy");
  mkdirSync(join(copy, "scripts"), { recursive: true });
  cpSync(dir, join(copy, "scripts", "guide-trial"), { recursive: true });
  symlinkSync(join(dir, "..", "release-wb"), join(copy, "scripts", "release-wb"));
  return join(copy, "scripts", "guide-trial");
}

test("tracer.carry names r1a's Sonnet CAD package, skips comment lines (the Haiku switch), and setup carries it with the given files", () => {
  const carry = readFileSync(join(dir, "tasks", "tracer.carry"), "utf8");
  const lines = carry.split("\n").filter((l) => l.trim() !== "" && !l.startsWith("#"));
  assert.deepEqual(lines, ["../2026-12-17-r1a/cad-sonnet/packages/cad"]);
  assert.match(carry, /^# .*cad-haiku\/packages\/cad/m, "the runner-up is written, commented out");
  const w = world();
  const copy = harnessCopy(w.root);
  // the trial dir's sibling, as the relative path reads it
  const env = { ...w.env, WB_TRIAL_DIR: join(w.root, "wb-trials", "2026-12-18-ladder2") };
  mkdirSync(join(w.root, "wb-trials", "2026-12-17-r1a", "cad-sonnet", "packages", "cad"), { recursive: true });
  writeFileSync(join(w.root, "wb-trials", "2026-12-17-r1a", "cad-sonnet", "packages", "cad", "cad.bench"), "bench 1\n");
  const s = spawnSync("bash", [join(copy, "setup.sh"), "tracer", "sonnet"], { env, encoding: "utf8" });
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const leg = join(w.root, "wb-trials", "2026-12-18-ladder2", "tracer-sonnet");
  for (const f of ["scenes.md", "glasses.csv", "parts.md", "packages/cad/cad.bench"]) assert.ok(existsSync(join(leg, f)), f);
  assert.equal(readFileSync(`${leg}.run/ladder.txt`, "utf8").trim(), "tracer");
  assert.deepEqual(Object.keys(JSON.parse(readFileSync(`${leg}.run/carried.json`, "utf8"))), ["cad"]);
});

// --- the smoke solution through the real wb ---

const common = spawnSync("git", ["-C", dir, "rev-parse", "--path-format=absolute", "--git-common-dir"], { encoding: "utf8" }).stdout.trim();
const main = process.env.WB_MAIN ?? dirname(common);
const wb = process.env.WB_BIN ?? join(main, "target/release/wb");
const skip = !existsSync(wb) && `no ${wb}`;
const furnace = readFileSync(join(dir, "ladder", "smoke", "tracer", "furnace.bench"), "utf8");

/** A leg holding the smoke Program (its ball keeps `absorb` of the room's light). @param {string} absorb */
function smokeLeg(absorb) {
  const root = scratch("trsmoke");
  const leg = join(root, "leg");
  mkdirSync(leg);
  writeFileSync(join(leg, "main.bench"), furnace.replace("param(0.0,", `param(${absorb},`));
  mkdirSync(`${leg}.run`);
  return { root, leg, wb, run: `${leg}.run` };
}

test("smoke: the furnace Program passes 4.2 and shares one function between the page's image and its surface", { skip, timeout: 120000 }, () => {
  const r = checkTracer(smokeLeg("0.0"));
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /PASS 4\.2 furnace scene 1/);
  assert.match(r.stdout, /NOTE 4\.3 .*one function \(shared by the CPU render and the surface: radiance/);
  assert.match(r.stdout, /NOTE 4\.4 wb gpu .*lowers/, "the surface lowers: no GPU needed for that much");
});

test("smoke: the same Program with a ball that keeps 30% of the light fails 4.2", { skip, timeout: 120000 }, () => {
  const r = checkTracer(smokeLeg("0.3"));
  assert.equal(r.status, 1, r.stdout);
  assert.match(r.stdout, /FAIL 4\.2 furnace scene 1/);
});

test("smoke: a leg with only a surface is read from the interpreter's reference floats (wb gpu), and the smoke's furnace is flat there too", { skip, timeout: 120000 }, () => {
  const l = smokeLeg("0.0");
  const read = gpuImage(wb, join(l.leg, "main.bench"), l.leg, 32);
  assert.ok("img" in read);
  const { img } = read;
  assert.equal(img.width, 32);
  assert.equal(img.channels, 4);
  assert.equal(ratioVerdict(patchStats(img, 1)).ok, true);
  const dark = smokeLeg("0.3");
  const bad = gpuImage(wb, join(dark.leg, "main.bench"), dark.leg, 32);
  assert.ok("img" in bad);
  assert.equal(ratioVerdict(patchStats(bad.img, 1)).ok, false);
});

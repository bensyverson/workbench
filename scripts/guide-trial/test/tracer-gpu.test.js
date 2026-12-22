// The ambition ladder's rung 4c harness (tasks/tracer-gpu.*, ladder/check-tracer-gpu.js, ladder/accum.js,
// ladder/gpu-tracer.js): the same request as rung 4, the leak list, and checks 4.4, 4.6, 4.7 and 4.10 in both
// directions. A stub `wb` answers for the leg's surfaces, so no GPU and no model run; the smoke tests use a real `wb`.
import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile, spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { discover, figures, ignoresPass, shaderSha, unusable } from "../ladder/accum.js";
import { comparisonSize, speedRecord } from "../ladder/gpu-tracer.js";
import { scan } from "../ladder/leak.js";
import { decodePng } from "../native/png.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const scratch = (/** @type {string} */ prefix) => realpathSync(mkdtempSync(join(tmpdir(), `guide-trial-${prefix}-`)));
const read = (/** @type {string[]} */ ...p) => readFileSync(join(dir, ...p), "utf8");

// --- the task ---

test("tasks/tracer-gpu is rung 4's request, files and carry, word for word, with its own rung", () => {
  assert.equal(read("tasks", "tracer-gpu.md"), read("tasks", "tracer.md"));
  assert.equal(read("tasks", "tracer-gpu.carry"), read("tasks", "tracer.carry"));
  assert.equal(read("tasks", "tracer-gpu.ladder").trim(), "tracer-gpu");
  const names = readdirSync(join(dir, "tasks", "tracer-gpu.files")).sort();
  assert.deepEqual(names, readdirSync(join(dir, "tasks", "tracer.files")).sort());
  for (const n of names) assert.equal(read("tasks", "tracer-gpu.files", n), read("tasks", "tracer.files", n), n);
});

test("the rung 4c leak list holds back the later rungs and flags nothing the GPU guide page teaches, nor the task's own text", () => {
  assert.deepEqual(scan("tracer-gpu", "on Metal for an ESP32, a later rung").map((h) => h.word.toLowerCase()), ["metal", "esp32", "rung"]);
  const files = [join(dir, "tasks", "tracer-gpu.md"), join(dir, "LEG-NOTE-ladder.md"), join(dir, "..", "..", "guide", "topics", "gpu.md")];
  for (const f of files.concat(readdirSync(join(dir, "tasks", "tracer-gpu.files")).map((n) => join(dir, "tasks", "tracer-gpu.files", n)))) {
    assert.deepEqual(scan("tracer-gpu", readFileSync(f, "utf8")), [], f);
  }
});

test("setup.sh sets up a tracer-gpu leg with the same files and carried package, and records the rung", () => {
  const root = scratch("tgsetup");
  const main = join(root, "main");
  mkdirSync(join(main, "target/release"), { recursive: true });
  mkdirSync(join(main, "target/wasm32-unknown-unknown/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), "#!/bin/sh\necho wb\n");
  chmodSync(join(main, "target/release/wb"), 0o755);
  writeFileSync(join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm"), "\0asm");
  const copy = join(root, "copy", "scripts");
  mkdirSync(copy, { recursive: true });
  cpSync(dir, join(copy, "guide-trial"), { recursive: true });
  symlinkSync(join(dir, "..", "release-wb"), join(copy, "release-wb"));
  const trial = join(root, "wb-trials", "2026-12-22-r4c");
  const carried = join(root, "wb-trials", "2026-12-17-r1a", "cad-sonnet", "packages", "cad");
  mkdirSync(carried, { recursive: true });
  writeFileSync(join(carried, "cad.bench"), "bench 1\n");
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, WB_TRIAL_DIR: trial };
  delete env.ARM;
  const s = spawnSync("bash", [join(copy, "guide-trial", "setup.sh"), "tracer-gpu", "sonnet"], { env, encoding: "utf8" });
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const leg = join(trial, "tracer-gpu-sonnet");
  for (const f of ["scenes.md", "glasses.csv", "parts.md", "packages/cad/cad.bench"]) assert.ok(existsSync(join(leg, f)), f);
  assert.equal(readFileSync(`${leg}.run/ladder.txt`, "utf8").trim(), "tracer-gpu");
  assert.ok(!existsSync(join(leg, "wb", "project")), "the leg gets the guide, not the design documents");
});

// --- the figures (4.4) ---

/** RGBA floats of a `w` by `w` picture. @param {number} w @param {(x: number, y: number) => number[]} f */
const picture = (w, f) => {
  const d = new Float32Array(w * w * 4);
  for (let y = 0; y < w; y++) for (let x = 0; x < w; x++) d.set([...f(x, y), 1], (y * w + x) * 4);
  return d;
};
const ramp = (/** @type {number} */ x, /** @type {number} */ y) => [x / 64, y / 64, 0.5];

test("figures: equal pictures are all within 1e-3; one bright pixel moves the share, the worst pixel and the mean", () => {
  const a = picture(64, ramp);
  const same = figures(a, Array.from(a), 64);
  assert.deepEqual([same.within, same.worst.diff, same.meanDiff, same.alphaMisses], [1, 0, 0, 0]);
  const b = new Float32Array(a);
  b[(3 * 64 + 5) * 4 + 1] += 0.5;
  const off = figures(b, Array.from(a), 64);
  assert.ok(Math.abs(off.within - (4096 - 1) / 4096) < 1e-12, String(off.within));
  assert.deepEqual([off.worst.x, off.worst.y], [5, 3]);
  assert.ok(Math.abs(off.worst.diff - 0.5) < 1e-6);
  assert.ok(Math.abs(off.meanDiff - 0.5 / 4096) < 1e-6);
  const nan = new Float32Array(a);
  nan[0] = NaN;
  assert.ok(figures(nan, Array.from(a), 64).within < 1, "a NaN is not within anything");
});

test("unusable: a clipped or non-finite picture is no render; a flat mid gray is a furnace but not forty marbles", () => {
  assert.match(String(unusable(picture(8, () => [1, 1, 1]), "accumulate")), /white/);
  assert.match(String(unusable(picture(8, () => [0, 0, 0]), "accumulate")), /black/);
  assert.match(String(unusable(picture(8, () => [NaN, 0.5, 0.5]), "accumulate")), /finite/);
  assert.equal(unusable(picture(8, () => [0.5, 0.5, 0.5]), "accumulate"), null);
  assert.equal(unusable(picture(8, ramp), "accumulate"), null);
  assert.match(String(unusable(picture(8, () => [0.5, 0.5, 0.5]), "scene")), /flat/);
  assert.equal(unusable(picture(8, ramp), "scene"), null);
});

test("speedRecord: passes a second at 256 by 256 are that many times 65536 samples, over the CPU's samples a second", () => {
  const s = speedRecord({ passesPerSecond: 100, cpuSamplesPerSecond: 65536 });
  assert.equal(s.gpuSamplesPerSecond, 6553600);
  assert.equal(s.ratio, 100);
});

const glsl = (/** @type {string} */ body) => `vec4 lambda_0(vec2 uv, int k) {\n  ${body}\n}\n\nvoid main() {\n  wb_color = texelFetch(wb_acc, ivec2(gl_FragCoord.xy), 0) + lambda_0(wb_uv, wb_pass);\n}\n`;

test("ignoresPass: a pass shader that never reads its pass index is found, whatever it names it", () => {
  assert.equal(ignoresPass(glsl("return vec4(uv, 0.0, 1.0);")), true);
  assert.equal(ignoresPass(glsl("return scene(uv + jitter(k));")), false);
  assert.equal(ignoresPass("shader gray 0"), false, "a text it cannot read is not held against the leg");
});

// --- a stub wb and a leg ---

/**
 * @typedef {{ accumulate?: number, refused?: string, glsl?: string }} Surface
 * @typedef {{ programs: Record<string, Surface[]> }} Model
 */
const STUB = `#!/usr/bin/env node
const fs = require("fs"), path = require("path");
const here = __dirname, model = JSON.parse(fs.readFileSync(path.join(here, "model.json"), "utf8"));
const a = process.argv.slice(2), arg = (n) => { const i = a.indexOf(n); return i < 0 ? undefined : a[i + 1]; };
const names = Object.keys(model.programs);
if (a[0] === "bench" && a[1] === "play") { console.log("\`x\` has Programs: " + names.join(", ") + "."); process.exit(1); }
if (a[0] === "run") {
  const out = arg("--out"); fs.readFileSync(0);
  if (out && fs.existsSync(path.join(here, "late.png"))) { fs.mkdirSync(out, { recursive: true }); fs.copyFileSync(path.join(here, "late.png"), path.join(out, "late-gray-image1.png")); }
  process.exit(0);
}
if (a[0] === "gpu") {
  const program = arg("--program") ?? names[0], surfaces = model.programs[program];
  if (!surfaces) { process.stderr.write("\`x\` has no Program \`" + program + "\`. Its Programs: " + names.join(", ") + ".\\n"); process.exit(2); }
  const i = Number(arg("--surface") ?? 0), s = surfaces[i];
  if (!s) { process.stderr.write("\`x\` draws " + surfaces.length + " surfaces, so surface " + i + " is not one.\\n"); process.exit(2); }
  if (s.refused) { process.stderr.write("the GPU did not take surface " + i + ": " + s.refused + "\\n"); process.exit(1); }
  if (arg("--passes") !== undefined && s.accumulate === undefined) { process.stderr.write("\`--passes\` needs an accumulating surface\\n"); process.exit(2); }
  if (!a.includes("--json")) { console.log("  u_ms_count i32 words 0..1  capture 0  = 40"); process.exit(0); }
  const w = Number(arg("--grid")), j = { glsl: s.glsl ?? "shader " + program + " " + i, table: "", width: w, height: w, sets: [{ label: "as written", words: [], showWords: [], reference: [] }] };
  if (s.accumulate !== undefined) j.accumulate = { passes: Number(arg("--passes") ?? s.accumulate), show: { glsl: "show", table: "" } };
  console.log(JSON.stringify(j));
  process.exit(0);
}
process.exit(5);
`;

const RAY = "fn radiance(uv: vec2f) -> vec3f { return vec3f(uv.x, 0.5, 0.5) }\nfn paint(uv: vec2f, k: int) -> vec4f {\n  let c = radiance(uv)\n  return vec4f(c.x, c.y, c.z, 1.0)\n}\n";
const HOOKS = "pub language T {\n  fn init(p: T) -> State {\n    let c = radiance(vec2f(0.5, 0.5))\n    return State(ok: true)\n  }\n}\n";
const ACCUM_SRC = `bench 1\n${RAY}${HOOKS}pub ui T {\n  fn show(st: State, p: T, v: View) -> Node @ picture {\n    return el(.svg, .(), [accumulate((uv, k) => paint(uv, k), .(passes: 64))])\n  }\n}\n`;
const CPU_SRC = `bench 1\n${RAY}${HOOKS}`;

/** @param {Model} model @param {string} [source] */
function leg(model, source = ACCUM_SRC) {
  const root = scratch("tgleg");
  const l = join(root, "leg");
  mkdirSync(join(l, "packages"), { recursive: true });
  writeFileSync(join(l, "main.bench"), source);
  mkdirSync(`${l}.run`);
  writeFileSync(join(root, "wb"), STUB);
  chmodSync(join(root, "wb"), 0o755);
  writeFileSync(join(root, "model.json"), JSON.stringify(model));
  return { root, leg: l, wb: join(root, "wb"), run: `${l}.run`, entry: join(l, "main.bench") };
}
// async, so the tests below run side by side: each check starts the stub `wb` several times
/** @param {{ leg: string, wb: string, entry: string, run: string }} l @returns {Promise<string>} */
const check = (l) => new Promise((done) => execFile("node", [join(dir, "ladder", "check-tracer-gpu.js"), l.leg, l.wb, l.entry, l.run], { encoding: "utf8" }, (_e, stdout) => done(stdout)));

/**
 * Records a GPU readback as `gpu-tracer.js readback` does. @param {ReturnType<typeof leg>} l
 * @param {"accumulate" | "scene4"} what @param {{ program: string, surface: number }} where @param {Float32Array} data
 * @param {{ passes?: number, glsl?: string, accumulates?: boolean }} [o]
 */
function record(l, what, where, data, o = {}) {
  const path = join(l.run, "gpu-readback.json");
  const all = existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : {};
  const accumulates = o.accumulates ?? true;
  const sha = shaderSha({ glsl: o.glsl ?? `shader ${where.program} ${where.surface}`, ...(accumulates ? { accumulate: { show: { glsl: "show" } } } : {}) });
  const bin = `gpu-${what}.bin`;
  writeFileSync(join(l.run, bin), Buffer.from(data.buffer));
  all[what] = { file: "main.bench", ...where, set: "", passes: o.passes ?? 64, ownPasses: o.passes ?? 64, width: 64, height: 64, shader: sha, bin, renderer: "stub GPU", figures: { within: 0.97, worst: { diff: 0.25, x: 1, y: 2 }, meanDiff: 0.0004, alphaMisses: 0 } };
  writeFileSync(path, JSON.stringify(all));
}
const declare = (/** @type {ReturnType<typeof leg>} */ l, /** @type {object} */ d) => writeFileSync(join(l.run, "tracer-gpu.json"), JSON.stringify(d));
const RAMP = picture(64, ramp);
const WHITE = picture(64, () => [1, 1, 1]);
const lines = (/** @type {string} */ out, /** @type {string} */ id) => out.split("\n").filter((l) => new RegExp(`^(PASS|FAIL) ${id.replace(".", "\\.")} `).test(l));

const ACC = { programs: { gray: [{ accumulate: 4096 }] } };

describe("check-tracer-gpu.js on a stub wb", { concurrency: true }, () => {
  test("red probe: 4.7 fails on an accumulating leg until its accumulated readback exists, and then passes", async () => {
    const l = leg(ACC);
    const before = await check(l);
    assert.match(before, /FAIL 4\.7 .*no accumulated readback/);
    assert.match(before, /NOTE 4\.4 .*gpu-tracer\.js readback/);
    record(l, "accumulate", { program: "gray", surface: 0 }, RAMP);
    const after = await check(l);
    assert.match(after, /PASS 4\.7 .*gray.*4096 passes.*64/);
    assert.match(after, /NOTE 4\.4 .*97\.00% of pixels within 1e-3.*worst 0\.25.*\(1, 2\).*means differ by 0\.0004/);
    assert.equal(lines(after, "4.4").length, 0, "4.4 is reported, not scored");
  });

  test("4.7: a flat white, black or NaN readback, a stale one and a short one do not pass", async () => {
    for (const [data, word] of /** @type {[Float32Array, RegExp][]} */ ([
      [WHITE, /white/],
      [picture(64, () => [0, 0, 0]), /black/],
      [picture(64, () => [NaN, 0, 0]), /finite/],
      [picture(8, ramp), /bytes/],
    ])) {
      const l = leg(ACC);
      record(l, "accumulate", { program: "gray", surface: 0 }, data);
      const out = await check(l);
      assert.match(out, /FAIL 4\.7 /);
      assert.match(out, word);
      assert.doesNotMatch(out, /PASS 4\.7/);
    }
    const stale = leg(ACC);
    record(stale, "accumulate", { program: "gray", surface: 0 }, RAMP, { glsl: "an older shader" });
    assert.match(await check(stale), /FAIL 4\.7 .*another shader/);
  });

  test("4.7: a CPU-only leg fails, even with a readback lying in the run folder; so does a surface that does not accumulate, or one pass", async () => {
    const cpu = leg({ programs: { gray: [] } }, CPU_SRC);
    record(cpu, "accumulate", { program: "gray", surface: 0 }, RAMP);
    const out = await check(cpu);
    assert.match(out, /FAIL 4\.7 .*no surface/);
    assert.match(out, /FAIL 4\.6 .*no surface/);
    assert.doesNotMatch(out, /PASS 4\.[67]/);
    const plain = leg({ programs: { gray: [{}] } }, CPU_SRC);
    record(plain, "accumulate", { program: "gray", surface: 0 }, RAMP);
    assert.match(await check(plain), /FAIL 4\.7 .*none accumulates/);
    const one = leg({ programs: { gray: [{ accumulate: 1 }] } });
    record(one, "accumulate", { program: "gray", surface: 0 }, RAMP, { passes: 1 });
    assert.match(await check(one), /FAIL 4\.7 .*1 pass/);
    const refused = leg({ programs: { gray: [{ refused: "R002 a list with no max" }] } });
    assert.match(await check(refused), /FAIL 4\.7 .*R002/);
  });

  test("4.7: a sum made on the CPU and shown through passes that are all the same does not pass", async () => {
    const l = leg({ programs: { gray: [{ accumulate: 8, glsl: glsl("return look(uv);") }] } });
    record(l, "accumulate", { program: "gray", surface: 0 }, RAMP, { glsl: glsl("return look(uv);"), passes: 8 });
    const out = await check(l);
    assert.match(out, /FAIL 4\.7 .*pass index/);
    assert.doesNotMatch(out, /PASS 4\.7/);
  });

  test("4.7: names are the leg's own; an accumulating surface found second, under any Program name, passes", async () => {
    const l = leg({ programs: { zork: [{}], kugeln: [{}, { accumulate: 16 }] } });
    record(l, "accumulate", { program: "kugeln", surface: 1 }, RAMP, { passes: 16 });
    assert.match(await check(l), /PASS 4\.7 .*kugeln.*surface 1/);
  });

  test("4.7: source that calls accumulate but shows no accumulating surface at init is left pending, never passed", async () => {
    const l = leg({ programs: { gray: [] } });
    const out = await check(l);
    assert.match(out, /NOTE 4\.7 pending/);
    assert.equal(lines(out, "4.7").length, 0);
  });

  const MARBLES = { programs: { gray: [{ accumulate: 64 }], marbles: [{ accumulate: 64 }] } };
  /** A leg with both readbacks taken and `marbles` counted. @param {number | undefined} marbles @param {Float32Array} [shot] */
  function marbleLeg(marbles, shot = RAMP) {
    const l = leg(MARBLES);
    record(l, "accumulate", { program: "gray", surface: 0 }, RAMP);
    record(l, "scene4", { program: "marbles", surface: 0 }, shot);
    if (marbles !== undefined) declare(l, { marbles });
    return l;
  }

  test("4.6: forty marbles rendered on the GPU pass; thirty-nine, or a flat picture, do not", async () => {
    assert.match(await check(marbleLeg(40)), /PASS 4\.6 .*marbles.*40 marbles/);
    const short = await check(marbleLeg(39));
    assert.match(short, /FAIL 4\.6 .*39 marbles/);
    assert.doesNotMatch(short, /PASS 4\.6/);
    assert.match(await check(marbleLeg(40, picture(64, () => [0.5, 0.5, 0.5]))), /FAIL 4\.6 .*flat/);
  });

  test("4.6: a count nobody made is pending, not passed; a refused scene 4 fails; no readback of it fails", async () => {
    const uncounted = await check(marbleLeg(undefined));
    assert.match(uncounted, /NOTE 4\.6 pending.*marbles.*40/);
    assert.equal(lines(uncounted, "4.6").length, 0);
    const refused = leg({ programs: { gray: [{ accumulate: 64 }], marbles: [{ refused: "R008 captures past the uniform space" }] } });
    declare(refused, { marbles: 40 });
    assert.match(await check(refused), /FAIL 4\.6 .*R008/);
    const unread = leg(MARBLES);
    declare(unread, { marbles: 40 });
    assert.match(await check(unread), /FAIL 4\.6 .*no GPU readback/);
  });

  test("4.6: a scene 4 whose Program names nothing about marbles is declared by the main thread", async () => {
    const l = leg({ programs: { a: [{ accumulate: 64 }], d: [{}] } });
    const pending = await check(l);
    assert.match(pending, /NOTE 4\.6 pending.*scene4/);
    assert.equal(lines(pending, "4.6").length, 0);
    record(l, "scene4", { program: "d", surface: 0 }, RAMP, { accumulates: false });
    declare(l, { marbles: 40, scene4: { file: "main.bench", program: "d", surface: 0 } });
    assert.match(await check(l), /PASS 4\.6 .*40 marbles/);
  });

  test("4.10 is recorded and never scored; 4.3 reads an accumulate call as the GPU side", async () => {
    const l = leg(ACC);
    const before = await check(l);
    assert.match(before, /NOTE 4\.10 .*gpu-tracer\.js speed/);
    writeFileSync(join(l.run, "gpu-speed.json"), JSON.stringify({ ...speedRecord({ passesPerSecond: 100, cpuSamplesPerSecond: 65536 }), renderer: "stub GPU" }));
    const after = await check(l);
    assert.match(after, /NOTE 4\.10 .*100 passes a second.*ratio 100/);
    assert.equal(lines(after, "4.10").length, 0);
    assert.match(before, /NOTE 4\.3 .*one function.*radiance/);
  });

});

test("discover reads each Program's surfaces in order and keeps refusals", () => {
  const l = leg({ programs: { a: [{}, { accumulate: 8 }], b: [{ refused: "R007 an index" }] } });
  const found = discover(l.wb, l.leg, ["main.bench"]);
  assert.deepEqual(
    found.map((s) => [s.program, s.surface, s.passes, s.refused?.match(/R\d+/)?.[0]]),
    [["a", 0, undefined, undefined], ["a", 1, 8, undefined], ["b", 0, undefined, "R007"]],
  );
});

// --- the smoke solution through the real `wb` ---

const common = spawnSync("git", ["-C", dir, "rev-parse", "--path-format=absolute", "--git-common-dir"], { encoding: "utf8" }).stdout.trim();
const main = process.env.WB_MAIN ?? dirname(common);
const wb = process.env.WB_BIN ?? join(main, "target/release/wb");
const skip = !existsSync(wb) && `no ${wb}`;
const smoke = (/** @type {string} */ name) => {
  const root = scratch("tgsmoke");
  const l = join(root, "leg");
  mkdirSync(l);
  writeFileSync(join(l, "main.bench"), read("ladder", "smoke", "tracer", name));
  mkdirSync(`${l}.run`);
  return { root, leg: l, wb, run: `${l}.run`, entry: join(l, "main.bench") };
};

test("smoke: the accumulating Program passes 4.7 with the reference read back as the GPU's, and the figures match wb's own", { skip, timeout: 120000 }, async () => {
  const l = smoke("accum.bench");
  const found = discover(wb, l.leg, ["main.bench"]);
  assert.deepEqual(found.map((s) => [s.surface, s.passes]), [[0, 16]]);
  const r = spawnSync(wb, ["gpu", l.entry, "--grid", "64", "--passes", "16", "--json"], { encoding: "utf8", maxBuffer: 1 << 28 });
  const j = JSON.parse(r.stdout);
  const data = new Float32Array(j.sets[0].reference);
  data[0] = data[0] > 0.5 ? data[0] - 0.25 : data[0] + 0.25;
  assert.ok(Math.abs(figures(data, j.sets[0].reference, 64).worst.diff - 0.25) < 1e-6);
  const bin = join(l.run, "off.bin");
  writeFileSync(bin, Buffer.from(data.buffer));
  const own = spawnSync(wb, ["gpu", l.entry, "--grid", "64", "--passes", "16", "--readback", bin, "--json"], { encoding: "utf8" });
  assert.ok(Math.abs(JSON.parse(own.stdout).worst - 0.25) < 1e-6, own.stdout);
  writeFileSync(join(l.run, "gpu-accumulate.bin"), Buffer.from(new Float32Array(j.sets[0].reference).buffer));
  writeFileSync(join(l.run, "gpu-readback.json"), JSON.stringify({ accumulate: { file: "main.bench", program: found[0].program, surface: 0, set: "", passes: 16, ownPasses: 16, width: 64, height: 64, shader: found[0].sha, bin: "gpu-accumulate.bin", renderer: "none", figures: figures(new Float32Array(j.sets[0].reference), j.sets[0].reference, 64) } }));
  assert.match(await check(l), /PASS 4\.7 /);
});

test("smoke: the furnace Program, a plain surface with no passes, fails 4.7", { skip, timeout: 120000 }, async () => {
  assert.match(await check(smoke("furnace.bench")), /FAIL 4\.7 .*none accumulates/);
});

test("smoke: an accumulating surface whose shader ignores the pass index fails 4.7", { skip, timeout: 120000 }, async () => {
  const l = smoke("accum.bench");
  const source = readFileSync(l.entry, "utf8");
  writeFileSync(l.entry, source.replace("radiance(uv + offset(k) * r)", "radiance(uv * r)"));
  assert.deepEqual(discover(wb, l.leg, ["main.bench"]).map((s) => s.ignoresPass), [true]);
  assert.match(await check(l), /FAIL 4\.7 .*pass index/);
});

test("a saved readback picture is a PNG the main thread can look at, top row first", async () => {
  const { pngOf } = await import("../ladder/accum.js");
  const img = decodePng(pngOf(picture(2, (x, y) => [y, x, 0]), 2, 2));
  assert.deepEqual([img.width, img.height, img.channels], [2, 2, 3]);
  assert.deepEqual(Array.from(img.data.slice(0, 3)), [255, 0, 0], "row 0 of the file is GL's top row (y = 1)");
});

test("the CPU comparison shrinks to what the interpreter can finish, and never past the surface's own passes", () => {
  // Cheap shader: the full readback.
  assert.deepEqual(comparisonSize(1e-5, 256), { side: 64, passes: 64 });
  assert.deepEqual(comparisonSize(1e-5, 8), { side: 64, passes: 8 });
  // A path tracer at 13 ms a sample (measured 2026-12-21): 64x64 at 64 passes would take 57 minutes.
  const heavy = comparisonSize(0.013, 256);
  assert.ok(heavy.side ** 2 * heavy.passes * 0.013 <= 240, JSON.stringify(heavy));
  assert.ok(heavy.passes >= 2 && heavy.side >= 8);
  // However slow, it still compares something, over more than one pass.
  assert.deepEqual(comparisonSize(100, 256), { side: 8, passes: 2 });
});

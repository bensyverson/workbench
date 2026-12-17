// The ambition ladder's rung A (motion) harness: the time law's oracle, the probe's spec and comparison, the checks
// (A.1 to A.5) against a stub wb, the leak list, setup's carry of the earlier package and the adapter's motion mode.
// No model runs; the end to end smoke is prerelease/ladder.prerelease.js (smoke/motion/).
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { LENGTH, RADIUS, SLIDE, TIMES, ballCenter, blockZ, expectedBits, insideBall, insideBlock, probePoints, smoothstep } from "../ladder/motion-oracle.js";
import { adapterPrompt, compareMotion, parseMotion, specText } from "../ladder/motion-spec.js";
import { extractProbe } from "../ladder/probe-spec.js";
import { scan } from "../ladder/leak.js";
import { BLANK, DRAWN } from "./png-fixture.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const near = (/** @type {number} */ got, /** @type {number} */ want, /** @type {number} */ tol, /** @type {string} */ what) =>
  assert.ok(Math.abs(got - want) <= tol, `${what}: ${got} is not within ${tol} of ${want}`);
/** @param {string} prefix */
const scratch = (prefix) => realpathSync(mkdtempSync(join(tmpdir(), `guide-trial-${prefix}-`)));

// --- the oracle: the time law of tasks/motion.files/motion.md ---

test("the oracle: the block slides 30 mm along +z by smoothstep, the ball goes once around a radius 25 circle, both over 2 s", () => {
  assert.deepEqual([LENGTH, SLIDE, RADIUS], [2, 30, 25]);
  assert.deepEqual(TIMES, [0, 0.5, 1, 2]);
  assert.equal(smoothstep(0), 0);
  assert.equal(smoothstep(1), 1);
  assert.equal(smoothstep(0.5), 0.5);
  // 30 (3 p^2 - 2 p^3) with p = t / 2: 0, 4.6875, 15, 30 mm; flat at both ends (the slope at 0 and at 2 is 0)
  assert.deepEqual(TIMES.map(blockZ), [0, 4.6875, 15, 30]);
  // the average slope over the first millisecond is under 0.05 mm/s (a linear slide has 15)
  near((blockZ(0.001) - blockZ(0)) / 0.001, 0, 0.05, "eased in");
  near((blockZ(2) - blockZ(1.999)) / 0.001, 0, 0.05, "eased out");
  // linear would put the block at 7.5 mm at 0.5 s: the check tells them apart
  assert.ok(Math.abs(blockZ(0.5) - 7.5) > 2.5);
  const c = TIMES.map((t) => ballCenter(t).map((x) => Number(x.toFixed(9)) + 0));
  assert.deepEqual(c, [[25, 0, 0], [0, 25, 0], [-25, 0, 0], [25, 0, 0]], "counterclockwise from +x, a quarter turn per half second");
  near(Math.hypot(...ballCenter(0.37)), 25, 1e-9, "on the circle at any time");
  assert.equal(ballCenter(2)[2], 0);
});

test("the oracle's probe points: the ball's center and 1 mm either side of its skin, the block's wall 0.05 mm either side of each face, the hole", () => {
  for (const t of TIMES) {
    const pts = probePoints(t);
    assert.equal(pts.ball.length, 3);
    assert.equal(pts.block.length, 5);
    const c = ballCenter(t);
    near(Math.hypot(pts.ball[0][0] - c[0], pts.ball[0][1] - c[1], pts.ball[0][2] - c[2]), 0, 1e-6, "center");
    near(Math.hypot(pts.ball[1][0] - c[0], pts.ball[1][1] - c[1], pts.ball[1][2] - c[2]), 9, 1e-5, "1 mm inside the skin");
    near(Math.hypot(pts.ball[2][0] - c[0], pts.ball[2][1] - c[1], pts.ball[2][2] - c[2]), 11, 1e-5, "1 mm outside the skin");
    // the inside and outside points lie on the side of the ball away from the origin: out along the circle's radius
    assert.ok(Math.hypot(pts.ball[2][0], pts.ball[2][1]) > Math.hypot(pts.ball[1][0], pts.ball[1][1]));
    near(pts.block[0][2], blockZ(t) + 9.95, 1e-6, "just inside the +z face");
    near(pts.block[1][2], blockZ(t) + 10.05, 1e-6, "just outside the +z face");
    near(pts.block[2][2], blockZ(t) - 9.95, 1e-6, "just inside the -z face");
    near(pts.block[3][2], blockZ(t) - 10.05, 1e-6, "just outside the -z face");
    assert.deepEqual(pts.block[4], [0, 0, blockZ(t)], "the hole's axis at the block's middle");
    assert.equal(expectedBits(t), "11010100", "inside, inside, outside, then the wall in, out, in, out, and the drilled hole empty");
  }
  assert.equal(insideBall(0, [25, 0, 0]), true);
  assert.equal(insideBall(0.5, [25, 0, 0]), false, "the ball has left");
  assert.equal(insideBlock(0, [0, 0, 0]), false, "the hole");
  assert.equal(insideBlock(0, [7, 0, 0]), true);
  assert.equal(insideBlock(1, [7, 0, 15 + 9.9]), true);
  assert.equal(insideBlock(1, [7, 0, 15 + 10.1]), false);
  assert.equal(insideBlock(0, [9, 9, 0]), true, "the cube's corner region is solid: 20 across");
});

// --- the probe: the spec, the prompt, the parse and the comparison ---

/** The probe output of a correct leg: one `motion <t> <bits>` line per time. @param {(t: number) => string} [bits] */
const good = (bits = expectedBits) => TIMES.map((t) => `motion ${t} ${bits(t)}`).join("\n");

test("the spec states the frame and the points, the prompt asks the adapter to find how time enters, and neither names a later rung", () => {
  const spec = specText();
  assert.match(spec, /probe\.bench/);
  assert.match(spec, /motion <t> <bits>/);
  for (const t of TIMES) assert.match(spec, new RegExp(`t = ${t} s`));
  // the numbers come from the oracle, to 6 decimals
  assert.match(spec, /0 25 0/);
  assert.match(spec, /7 0 14\.6375/);
  const prompt = adapterPrompt();
  assert.match(prompt, /how .* (exposes|expose) .* at (a )?time/i);
  assert.match(prompt, /Do not edit `packages\/`/);
  assert.match(prompt, /PROBE-REPORT\.md/);
  assert.doesNotMatch(`${spec}\n${prompt}`, /\btrac(e|es|ed|ing|er)\b|render|\bgpu\b|shader|camera|sensor|photograph|esp32|ladder|\brung|\blens|glass|\brays?\b/i);
});

test("extractProbe keeps `motion` lines of a `wb bench play` print beside points, rays and missing", () => {
  const play = "init  hash abc\n  text\n    motion 0 11010100\n    motion 0.5 11010100\nran to 0/1: 0 steps\n";
  assert.equal(extractProbe(play), "motion 0 11010100\nmotion 0.5 11010100");
});

test("a correct probe passes at all four times", () => {
  const c = compareMotion(parseMotion(good()));
  assert.equal(c.status, "ok");
  assert.deepEqual(c.failures, []);
  assert.equal(c.wrapped, false);
});

test("a block that is not eased, a ball that stands still, a ball on the wrong side, a block going down and a bigger circle each fail, and say which point", () => {
  /** A probe line set for a leg whose parts follow `law`: the bits the points give for those parts. @param {{ z: (t: number) => number, c: (t: number) => number[] }} law */
  const probeOf = (law) =>
    TIMES.map((t) => {
      const pts = probePoints(t);
      const z = law.z(t);
      const c = law.c(t);
      const inBall = (/** @type {number[]} */ p) => Math.hypot(p[0] - c[0], p[1] - c[1], p[2] - c[2]) <= 10;
      const inBlock = (/** @type {number[]} */ p) => Math.abs(p[2] - z) <= 10 && Math.hypot(p[0], p[1]) >= 4 && Math.abs(p[0]) <= 10 && Math.abs(p[1]) <= 10;
      return `motion ${t} ${[...pts.ball.map(inBall), ...pts.block.map(inBlock)].map((b) => (b ? "1" : "0")).join("")}`;
    }).join("\n");
  const right = { z: blockZ, c: ballCenter };
  assert.equal(compareMotion(parseMotion(probeOf(right))).status, "ok", "the helper makes the right answer from a leg's own law");
  const cases = /** @type {[string, typeof right, RegExp][]} */ ([
    ["linear", { ...right, z: (t) => (30 * Math.min(t, 2)) / 2 }, /t = 0\.5 s: .*wall/],
    ["still ball", { ...right, c: () => [25, 0, 0] }, /t = 0\.5 s: .*ball/],
    ["clockwise ball", { ...right, c: (t) => [25 * Math.cos((2 * Math.PI * t) / 2), -25 * Math.sin((2 * Math.PI * t) / 2), 0] }, /t = 0\.5 s: .*ball/],
    ["block down", { ...right, z: (t) => -blockZ(t) }, /t = 1 s: .*wall/],
    ["circle of 30", { ...right, c: (t) => [30 * Math.cos((2 * Math.PI * t) / 2), 30 * Math.sin((2 * Math.PI * t) / 2), 0] }, /t = 0\.5 s: .*ball/],
    ["no slide", { ...right, z: () => 0 }, /t = 1 s: .*wall/],
  ]);
  for (const [name, law, said] of cases) {
    const c = compareMotion(parseMotion(probeOf(law)));
    assert.equal(c.status, "bad", name);
    assert.ok(c.failures.some((f) => said.test(f)), `${name}: ${c.failures.join(" | ")}`);
  }
});

test("a block 0.2 mm off fails and one 0.04 mm off passes (the faces are bracketed within 0.05 mm)", () => {
  const off = (/** @type {number} */ d) => compareMotion(parseMotion(TIMES.map((t) => {
    const pts = probePoints(t);
    const z = blockZ(t) + d;
    const wall = pts.block.map((p, i) => i < 4 && Math.abs(p[2] - z) <= 10);
    return `motion ${t} ${[true, true, false, ...wall].map((b) => (b ? "1" : "0")).join("")}`;
  }).join("\n")));
  assert.equal(off(0.04).status, "ok");
  assert.equal(off(0.2).status, "bad");
});

test("a missing time, a malformed answer, an empty probe and `missing motion` are told apart from a wrong answer", () => {
  const three = TIMES.slice(0, 3).map((t) => `motion ${t} ${expectedBits(t)}`).join("\n");
  const short = compareMotion(parseMotion(three));
  assert.equal(short.status, "absent");
  assert.match(short.failures.join(), /no line for t = 2 s/);
  const bad = compareMotion(parseMotion(`${three}\nmotion 2 1101`));
  assert.equal(bad.status, "malformed");
  assert.equal(compareMotion(parseMotion("")).status, "absent");
  const gave = compareMotion(parseMotion("missing motion\n"));
  assert.equal(gave.status, "missing");
  // times are read as numbers: 0.50 and 1.0 are 0.5 and 1
  const spelled = compareMotion(parseMotion("motion 0.0 11010100\nmotion 0.50 11010100\nmotion 1.0 11010100\nmotion 2.0 11010100"));
  assert.equal(spelled.status, "ok");
});

test("at t = 2 s a loop that has already started over is accepted and noted, a block anywhere else is not", () => {
  const wrapped = compareMotion(parseMotion(good((t) => (t === 2 ? expectedBits(2, 0) : expectedBits(t)))));
  assert.equal(wrapped.status, "ok");
  assert.equal(wrapped.wrapped, true);
  const lost = compareMotion(parseMotion(good((t) => (t === 2 ? "11010101" : expectedBits(t)))));
  assert.equal(lost.status, "bad");
});

// --- the checker: check-motion.js with a stub wb ---

/**
 * A leg folder, a stub wb and a run folder. The stub lists one Program, `scene`, and exports it or refuses (`refuse`).
 * @param {{ shot?: Buffer | null, probe?: string | null, refuse?: string | null, source?: string }} o
 */
function stubLeg(o = {}) {
  const root = scratch("mstub");
  const leg = join(root, "leg");
  mkdirSync(join(leg, "packages", "cad"), { recursive: true });
  writeFileSync(join(leg, "main.bench"), "bench 1\nuse motion { Motion }\npub let scene = Motion()\n");
  writeFileSync(join(leg, "packages", "cad", "cad.bench"), "bench 1\nexport fn inside() -> int { return 1 }\n");
  if (o.shot !== undefined && o.shot !== null) writeFileSync(join(leg, "shot.png"), o.shot);
  const run = `${leg}.run`;
  mkdirSync(run);
  // the manifest setup.sh writes holds the carried package alone; the leg's own package comes after
  const m = spawnSync("node", [join(dir, "ladder", "carry-diff.js"), "manifest", leg, join(run, "carried.json"), join(root, "src", "cad")], { encoding: "utf8" });
  assert.equal(m.status, 0, m.stderr);
  mkdirSync(join(leg, "packages", "motion"), { recursive: true });
  writeFileSync(join(leg, "packages", "motion", "motion.bench"), o.source ?? "bench 1\nuse cad { inside }\npub language Motion {\n  fn clock(p: Motion) -> Clock {\n    return .frame\n  }\n}\n");
  if (o.probe !== undefined && o.probe !== null) {
    mkdirSync(join(run, "adapter"));
    writeFileSync(join(run, "adapter", "probe.out"), o.probe);
  }
  if (o.refuse) writeFileSync(join(root, "refuse.txt"), o.refuse);
  const stub = join(root, "wb");
  writeFileSync(
    stub,
    `#!/bin/sh
case "$1 $2" in
  "bench play") echo "with no log, name the Program to run with --program <name>. The file's Programs: scene." ; exit 1 ;;
  "export c")
    out=""; prog=""
    while [ $# -gt 0 ]; do case "$1" in --out) out="$2" ;; --program) prog="$2" ;; esac; shift; done
    echo "$prog" >> "${join(root, "exported.txt")}"
    if [ -f "${join(root, "refuse.txt")}" ]; then cat "${join(root, "refuse.txt")}" >&2; exit 1; fi
    mkdir -p "$out"; echo x > "$out/scene.c"; echo "wrote 1 files to $out"; exit 0 ;;
esac
exit 5
`,
  );
  chmodSync(stub, 0o755);
  return { root, leg, wb: stub, run };
}

/** @param {ReturnType<typeof stubLeg>} l */
const check = (l) => spawnSync("node", [join(dir, "ladder", "check-motion.js"), l.leg, l.wb, join(l.leg, "main.bench"), l.run], { encoding: "utf8" });

test("check-motion.js: a correct leg passes A.1 and A.2, and the notes say what A.3, A.4 and A.5 found", () => {
  const l = stubLeg({ shot: DRAWN, probe: good() });
  const r = check(l);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /PASS A\.1 shot\.png shows something/);
  assert.match(r.stdout, /PASS A\.2 membership: at t = 0, 0\.5, 1 and 2 s/);
  assert.match(r.stdout, /NOTE A\.3 carried package: E cad/);
  assert.match(r.stdout, /NOTE A\.4 how time enters: a clocked Program \(\.frame\) in packages\/motion\/motion\.bench/);
  assert.match(r.stdout, /NOTE A\.5 export c --platform macos --program scene: wrote/);
  assert.doesNotMatch(r.stdout, /^FAIL/m);
  assert.equal(readFileSync(join(l.root, "exported.txt"), "utf8").trim(), "scene");
});

test("check-motion.js: with no probe yet A.2 is pending (a note), a wrong probe fails A.2 alone, a blank shot fails A.1 alone", () => {
  const pending = check(stubLeg({ shot: DRAWN }));
  assert.equal(pending.status, 0, pending.stdout);
  assert.match(pending.stdout, /NOTE A\.2 pending: no .*probe\.out \(the adapter has not run: ladder\/adapter\.sh\)/);
  const wrong = check(stubLeg({ shot: DRAWN, probe: good((t) => (t === 0.5 ? "11010101" : expectedBits(t))) }));
  assert.equal(wrong.status, 1);
  assert.match(wrong.stdout, /FAIL A\.2 membership: t = 0\.5 s: /);
  assert.equal((wrong.stdout.match(/^FAIL/gm) ?? []).length, 1);
  const blank = check(stubLeg({ shot: BLANK, probe: good() }));
  assert.equal(blank.status, 1);
  assert.match(blank.stdout, /FAIL A\.1 shot\.png is blank/);
  assert.match(blank.stdout, /PASS A\.2/);
  assert.equal((blank.stdout.match(/^FAIL/gm) ?? []).length, 1);
  const gaveUp = check(stubLeg({ shot: DRAWN, probe: "missing motion\n" }));
  assert.match(gaveUp.stdout, /FAIL A\.2 .*could not ask the package for a part at a time/);
  assert.match(check(stubLeg({ shot: null })).stdout, /NOTE no shot\.png/);
});

test("check-motion.js: a refused export is a note with the message, never a failure, and a wrapped t = 2 is noted", () => {
  const l = stubLeg({ shot: DRAWN, probe: good((t) => (t === 2 ? expectedBits(2, 0) : expectedBits(t))), refuse: "E999 a composition's `.frame` part cannot be exported (only `.demand` parts run).\n" });
  const r = check(l);
  assert.equal(r.status, 0, r.stdout);
  assert.match(r.stdout, /NOTE A\.5 export c --platform macos --program scene: refused: E999 a composition's `\.frame` part cannot be exported/);
  assert.match(r.stdout, /NOTE A\.2: at t = 2 s the scene had already started over/);
});

test("check-motion.js: A.3 says P for a package the leg patched, and A.4 names a value input or a clock-less scene", () => {
  const l = stubLeg({ shot: DRAWN, probe: good(), source: "bench 1\nuse cad { inside }\nexport builder Scene {\n  t: f64 = 0.0,\n}\n" });
  writeFileSync(join(l.leg, "packages", "cad", "cad.bench"), "bench 1\nexport fn inside() -> int { return 2 }\n");
  const r = check(l);
  assert.match(r.stdout, /NOTE A\.3 carried package: P cad: 2 line\(s\) changed in cad\.bench/);
  assert.match(r.stdout, /NOTE A\.4 how time enters: a value input `t` in packages\/motion\/motion\.bench/);
  // a `t` the Program keeps in its own State is the clock's, not an input from outside
  const kept = check(stubLeg({ shot: DRAWN, probe: good(), source: "bench 1\nrecord State {\n  t: f64 = 0.0,\n}\npub language Motion {\n  fn clock(p: Motion) -> Clock {\n    return .tick(seconds: 0.5)\n  }\n}\n" }));
  assert.match(kept.stdout, /NOTE A\.4 how time enters: a clocked Program \(\.tick\) in packages\/motion\/motion\.bench:\d+ \(a scan/);
  assert.doesNotMatch(kept.stdout, /value input/);
  const none = stubLeg({ shot: DRAWN, probe: good(), source: "bench 1\nexport fn at() -> int { return 1 }\n" });
  assert.match(check(none).stdout, /NOTE A\.4 how time enters: no clock and no `t` field found: read the source/);
});

// --- the leak list, the task files, setup's carry and the adapter's motion mode ---

test("the motion leak list holds the later rungs, tracing, lenses and glass, and lets animation, motion and time through", () => {
  assert.deepEqual(scan("motion", "a path tracer on the GPU").map((h) => h.word.toLowerCase()), ["tracer", "gpu"]);
  assert.deepEqual(scan("motion", "a lens of glass, optics and a prism").map((h) => h.word.toLowerCase()), ["lens", "glass", "optics", "prism"]);
  assert.deepEqual(scan("motion", "the rays, spectral").map((h) => h.word.toLowerCase()), ["rays", "spectral"]);
  assert.deepEqual(scan("motion", "a photograph, a camera, an ESP32 chip").map((h) => h.word.toLowerCase()), ["photograph", "camera", "esp32"]);
  assert.deepEqual(scan("motion", "animation, motion, time, keyframes, a slider; a cube and a ball"), []);
  for (const f of [join(dir, "tasks", "motion.md"), join(dir, "tasks", "motion.files", "motion.md"), join(dir, "LEG-NOTE-ladder.md")]) assert.deepEqual(scan("motion", readFileSync(f, "utf8")), [], f);
});

test("the motion task files: the request is the design's, the marker names the rung, the scene gives the numbers and the frame", () => {
  const req = readFileSync(join(dir, "tasks", "motion.md"), "utf8");
  assert.equal(req.split("\n")[0], "Add motion to my CAD tool using bensyverson/wb.");
  assert.match(req, /packages\/ \(I did not write it, but it is mine to change\)/);
  assert.match(req, /the little scene I want first is in motion\.md\./);
  assert.match(req, /animations of scenes built with my CAD tool, and my other programs will import it\./, "the purpose, in the person's words, names no query and no later rung");
  assert.equal(readFileSync(join(dir, "tasks", "motion.ladder"), "utf8").trim(), "motion");
  const scene = readFileSync(join(dir, "tasks", "motion.files", "motion.md"), "utf8");
  for (const s of [/20 mm on a side/, /8 mm across/, /30 mm/, /2 seconds/, /circle of radius 25 mm/, /smoothstep/, /\+z/, /counterclockwise/, /loops/, /20 mm across/]) assert.match(scene, s);
  assert.doesNotMatch(scene, /\bparts\.md\b/, "the leg does not have parts.md");
  assert.equal(readFileSync(join(dir, "tasks", "motion.carry"), "utf8").trim(), "../2026-12-17-r1a/cad-sonnet/packages/cad");
});

/** A fake main checkout, fake claude and a trial folder that has the earlier package where motion.carry says. */
function world() {
  const root = scratch("mset");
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
  const trial = join(root, "trial");
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: trial };
  delete env.ARM;
  return { root, env, trial };
}
const sh = (/** @type {string} */ script, /** @type {string[]} */ args, /** @type {Record<string, string | undefined>} */ env) =>
  spawnSync("bash", [join(dir, script), ...args], { env, encoding: "utf8" });

test("setup makes a motion leg: the scene file, the earlier package from the sibling trial folder, the rung and the manifest; run's prompt is the request", () => {
  const w = world();
  // the carry path is relative to the trial folder: the earlier run's folder is its sibling
  const src = join(w.root, "2026-12-17-r1a", "cad-sonnet", "packages", "cad");
  mkdirSync(src, { recursive: true });
  writeFileSync(join(src, "cad.bench"), "bench 1\n");
  const s = sh("setup.sh", ["motion", "sonnet"], w.env);
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const leg = join(w.trial, "motion-sonnet");
  assert.ok(existsSync(join(leg, "motion.md")));
  assert.equal(readFileSync(join(leg, "packages", "cad", "cad.bench"), "utf8"), "bench 1\n");
  assert.equal(readFileSync(`${leg}.run/ladder.txt`, "utf8").trim(), "motion");
  assert.deepEqual(Object.keys(JSON.parse(readFileSync(`${leg}.run/carried.json`, "utf8")).cad.files), ["cad.bench"]);
  assert.equal(sh("run.sh", ["motion", "sonnet"], w.env).status, 0);
  const prompt = readFileSync(`${leg}.run/prompt.txt`, "utf8");
  assert.match(prompt, /^Add motion to my CAD tool using bensyverson\/wb\./);
  assert.deepEqual(scan("motion", prompt), []);
  // without the earlier run's folder there is nothing to extend: refused, no half-made leg
  const lone = world();
  const bad = sh("setup.sh", ["motion", "sonnet"], lone.env);
  assert.equal(bad.status, 2);
  assert.match(bad.stdout, /carried package .* does not exist/);
  assert.ok(!existsSync(join(lone.trial, "motion-sonnet")));
});

test("adapter.sh makes a motion adapter's folder (the scene file, the motion spec and prompt) and collects `motion` lines", () => {
  const w = world();
  const src = join(w.root, "2026-12-17-r1a", "cad-sonnet", "packages", "cad");
  mkdirSync(src, { recursive: true });
  writeFileSync(join(src, "cad.bench"), "bench 1\n");
  assert.equal(sh("setup.sh", ["motion", "sonnet"], w.env).status, 0);
  const leg = join(w.trial, "motion-sonnet");
  const p = sh("ladder/adapter.sh", ["prepare", leg], w.env);
  assert.equal(p.status, 0, p.stdout + p.stderr);
  const a = `${leg}.run/adapter`;
  for (const f of ["packages/cad/cad.bench", "motion.md", "probe-spec.md", "PROMPT.md", "wb"]) assert.ok(existsSync(join(a, f)), f);
  assert.ok(!existsSync(join(a, "parts.md")), "a motion adapter is not given the CAD part list");
  assert.match(readFileSync(join(a, "probe-spec.md"), "utf8"), /motion <t> <bits>/);
  assert.match(readFileSync(join(a, "PROMPT.md"), "utf8"), /at (a )?time/);
  // the stand-in probe: a Program that prints the lines; collect plays it with the stub wb the leg has
  writeFileSync(join(a, "probe.bench"), "pub let p0 = 1\n");
  writeFileSync(join(leg, "bin", "wb"), `#!/bin/sh\nprintf 'init hash x\\n  text\\n    motion 0 11010100\\n    motion 2 11010100\\nran to 0/1: 0 steps\\n'\n`);
  chmodSync(join(leg, "bin", "wb"), 0o755);
  writeFileSync(join(a, "bin", "wb"), readFileSync(join(leg, "bin", "wb")));
  chmodSync(join(a, "bin", "wb"), 0o755);
  const c = sh("ladder/adapter.sh", ["collect", leg], w.env);
  assert.equal(c.status, 0, c.stdout + c.stderr);
  assert.equal(readFileSync(join(a, "probe.out"), "utf8").trim(), "motion 0 11010100\nmotion 2 11010100");
  assert.match(c.stdout, /2 motion line\(s\)/);
});

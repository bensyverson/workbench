import { test } from "node:test";
import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { CASES, FAULTS } from "../cases.js";
import { caseArgs, gridLabel, jobOf, outsideFigure, pageHtml, parsePixel, plain, programOf, readbackBytes, softwareRenderer } from "../lib.js";

test("a fault counts as caught only by wb's verdict (exit 1), never by a failure to compare", () => {
  assert.equal(outsideFigure({ ok: false, status: 1, text: "" }), true);
  assert.equal(outsideFigure({ ok: true, status: 0, text: "" }), false);
  for (const status of [2, 4, 5]) assert.throws(() => outsideFigure({ ok: false, status, text: "bad" }), /did not compare/);
});

test("plain drops imports and `export`, so a module loads as script from file://", () => {
  const text = `import { a } from "./abi.js";\nexport const x = 1;\nexport function f() {}\nconst y = "import z from 'q'";\n`;
  assert.equal(plain(text), `const x = 1;\nfunction f() {}\nconst y = "import z from 'q'";\n`);
});

test("the page holds the real web/gpu.js and abi.js and the jobs, and escapes `<` in them", () => {
  const html = pageHtml([{ glsl: "a < b </script>", table: "00", width: 2, height: 1, words: [[1, 2]] }]);
  assert.match(html, /function createGpu\(/);
  assert.match(html, /const GPU_ANSWER = /);
  assert.equal(html.split("</script>").length, 2, "only the page's own script close");
  assert.match(html, /a \\u003c b \\u003c\/script>/);
  assert.match(html, /id="result"/);
});

test("the page marks itself done, so the Chromium engine of the shared driver reads it once finished", () => {
  const html = pageHtml([{ glsl: "", table: "00", width: 1, height: 1, words: [] }]);
  assert.match(html, /result\.setAttribute\("data-done", "ok"\)/);
});

test("a renderer is a software rasterizer only by its vendor or renderer string", () => {
  /** @param {string} renderer @param {string} [vendor] */
  const r = (renderer, vendor = "Google Inc.") => ({ vendor, renderer, version: "WebGL 2.0", floatReadback: true });
  assert.equal(softwareRenderer(r("ANGLE (Apple, ANGLE Metal Renderer: Apple M5 Pro)")), false);
  assert.equal(softwareRenderer(r("ANGLE (Google, SwiftShader Device)")), true);
  assert.equal(softwareRenderer(r("llvmpipe", "WebKit")), true);
});

test("a readback is the sets' floats one after another", () => {
  const a = Buffer.from(new Float32Array([1, 2]).buffer).toString("base64");
  const b = Buffer.from(new Float32Array([3]).buffer).toString("base64");
  assert.deepEqual([...new Float32Array(new Uint8Array(readbackBytes([a, b])).buffer)], [1, 2, 3]);
});

test("a case's arguments name its file, grid and each param set, and its override only with the reason", () => {
  const [c] = CASES;
  assert.deepEqual(caseArgs(c).slice(0, 4), ["gpu", c.file, "--grid", c.grid]);
  assert.equal(caseArgs(c).filter((x) => x === "--set").length, c.sets.length);
  assert.ok(!caseArgs(c).includes("--tolerance"));
  const o = caseArgs({ ...c, figure: { tolerance: 0.01, reason: "a fixture" } });
  assert.deepEqual(o.slice(-4), ["--tolerance", "0.01", "--reason", "a fixture"]);
});

test("the recorded cases cover every fields sketch and the picture blur and the data textures (swirl at 74 last), and only the warp's stress case overrides the figure, with a reason", () => {
  assert.deepEqual(CASES.map((c) => [c.name, c.grid]), [
    ["noise-64", "64"], ["lens-64", "64"], ["chart-64", "64"], ["blur-64", "64"], ["data-64", "64"], ["data-wrap-64", "64"], ["accum-64", "64"], ["swirl-150", "150"], ["bulge-150", "150"], ["domain-warp-132x90", "132x90"],
    ["domain-warp-stress", "132x90"], ["coverage-64x48", "64x48"], ["swirl-74", "74"],
  ]);
  assert.deepEqual(CASES.filter((c) => c.figure).map((c) => c.name), ["domain-warp-stress"]);
  const f = CASES.find((c) => c.figure)?.figure;
  assert.ok(f && f.tolerance === 1e-2 && f.reason.length > 40);
  assert.equal(CASES.find((c) => c.name === "domain-warp-132x90")?.sets.length, 9, "every palette crossed with every level");
  assert.equal(CASES.find((c) => c.name === "domain-warp-stress")?.sets.length, 6);
  for (const c of CASES.filter((x) => x.name !== "domain-warp-132x90" && x.name !== "domain-warp-stress")) assert.equal(c.sets.length, 3, c.name);
});

test("a grid prints as <w>x<h>: a bare size is square and a pair stays as written", () => {
  assert.equal(gridLabel("74"), "74x74");
  assert.equal(gridLabel("132x90"), "132x90");
});

test("a case's view is passed to wb gpu as --view, before the sets", () => {
  const chart = CASES.find((c) => c.name === "chart-64");
  assert.ok(chart?.view);
  const args = caseArgs(chart);
  assert.deepEqual(args.slice(args.indexOf("--view"), args.indexOf("--view") + 2), ["--view", chart.view]);
  assert.ok(args.indexOf("--view") < args.indexOf("--set"));
  assert.ok(!caseArgs({ name: "n", file: "f.bench", grid: "8", sets: ["a=1"] }).includes("--view"));
});

test("every fault has its own id, a kind and a site that must be in the text it plants into", () => {
  assert.equal(new Set(FAULTS.map((f) => f.id)).size, FAULTS.length);
  for (const f of FAULTS) assert.throws(() => f.plant("void main() {}\n"), /site|not in the emitted text/, f.id);
  /** @type {Set<string>} */
  const kinds = new Set(FAULTS.map((f) => f.kind));
  for (const k of ["operator", "constant", "swizzle", "rounding"]) assert.ok(kinds.has(k), `a ${k} fault`);
  for (const f of FAULTS.filter((x) => x.escapes)) assert.ok(f.escapes && f.escapes.length > 20, `${f.id} states why it escapes`);
});

test("a fault is planted once, in the one place it names", () => {
  const f = FAULTS.find((x) => x.id === "turn-adds");
  assert.ok(f);
  assert.equal(f.plant("float th = (pc * pc) * angle;"), "float th = (pc * pc) + angle;");
  assert.throws(() => f.plant("(pc * pc) * angle (pc * pc) * angle"), /2 times/);
});

test("the pixel command's line becomes a case and a pixel, and refuses what wb gpu --pixel needs and lacks", () => {
  const got = parsePixel(["examples/fields-live/fields.bench", "--grid", "150", "--pixel", "30,40", "--set", "angle=2.4", "--set", "angle=-5.5"]);
  assert.deepEqual(got, { case: { name: "pixel", file: "examples/fields-live/fields.bench", grid: "150", sets: ["angle=2.4", "angle=-5.5"] }, pixel: "30,40" });
  assert.deepEqual(caseArgs(got.case).slice(0, 4), ["gpu", "examples/fields-live/fields.bench", "--grid", "150"]);
  assert.throws(() => parsePixel(["f.bench", "--grid", "8"]), /--pixel/);
  assert.throws(() => parsePixel(["--grid", "8", "--pixel", "1,1"]), /file/);
  assert.throws(() => parsePixel(["f.bench", "--pixel", "1,1"]), /--grid/);
});

test("an accumulating case asks wb gpu for its passes, and its job carries the show program and each set's show words", () => {
  const c = CASES.find((x) => x.name === "accum-64");
  assert.ok(c && c.passes === 16);
  const args = caseArgs(c);
  assert.deepEqual(args.slice(args.indexOf("--passes"), args.indexOf("--passes") + 2), ["--passes", "16"]);
  assert.ok(!caseArgs({ ...c, passes: undefined }).includes("--passes"), "a plain case adds none");
  const shader = {
    glsl: "pass", table: "aa", width: 2, height: 2,
    accumulate: { passes: 3, show: { glsl: "show", table: "bb" } },
    sets: [{ label: "a", words: [1], showWords: [7, 8], reference: [] }, { label: "b", words: [2], reference: [] }],
  };
  assert.deepEqual(jobOf(shader).accumulate, { passes: 3, show: { glsl: "show", table: "bb" }, showWords: [[7, 8], []] });
  assert.equal(jobOf({ ...shader, accumulate: undefined }).accumulate, undefined);
});

test("the page holds the accumulation's targets as well as gpu.js, and composes an accumulating draw after the passes", () => {
  const html = pageHtml([{ glsl: "p", table: "00", width: 1, height: 1, words: [[1]], accumulate: { passes: 2, show: { glsl: "s", table: "00" }, showWords: [[9]] } }]);
  assert.match(html, /function makeTargets\(/);
  assert.match(html, /\[\.\.\.words, showId, job\.accumulate\.passes, \.\.\.job\.accumulate\.showWords\[s\]\]/);
});

test("a case's program is asked for without the interpreter's pixels, which the comparison computes once", () => {
  const dir = mkdtempSync(join(tmpdir(), "gpu-parity-test-"));
  const wb = join(dir, "wb");
  // stands in for `wb`: it answers with the arguments it was given
  writeFileSync(wb, `#!/usr/bin/env node\nprocess.stdout.write(JSON.stringify(process.argv.slice(2)));\n`);
  chmodSync(wb, 0o755);
  const c = { name: "a", file: "a.bench", grid: "8", sets: ["k=1"] };
  assert.deepEqual(programOf(wb, c), [...caseArgs(c), "--json", "--no-reference"]);
});

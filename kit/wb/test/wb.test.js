// kit/wb on a composition that is not a game (a step sequencer playing a synth voice): what `open` and `play` find,
// and the rows `format` prints.

import { test } from "node:test";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { readFileSync } from "node:fs";
import { open, play, format, exitOf, envelope, packagesOf, check, formatCheck, checkExit } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";
import { duo, edit, GLUE, SECOND_PUSH } from "../../../scripts/wb/test/fixture.js";

/** @param {Parameters<typeof duo>[0]} [faults] @param {Partial<Parameters<typeof play>[1]>} [options] */
const report = async (faults, options = {}) => play(await open(await duo(faults), ENV), options, ENV);

/** @param {Awaited<ReturnType<typeof report>>} r */
const codes = (r) => r.diagnostics.map((d) => d.code);

const NOT_RUN = ["lead.view.face", "lead.view.patch", "seq.view.roll"].map((address) => ({ address, kind: "element", checked: false, why: "custom element: only a browser runs it" }));

test("packagesOf names the package folders a glue imports, and nothing else it imports", () => {
  assert.deepEqual(packagesOf(GLUE), ["voice", "keys"]);
  assert.deepEqual(packagesOf(`import "./a.js"; import "../b.js"; import "/c.js"; import { workbench } from "kit/workbench"; import "d"; import "d";`), ["d"]);
});

test("a package folder the glue only re-exports is one it needs, and a missing one is said", async () => {
  const source = await duo();
  source.glue.text += `export * as spare from "spare";\n`;
  assert.deepEqual(packagesOf(source.glue.text), ["voice", "keys", "spare"]);
  const opened = await open(source, ENV);
  assert.ok(opened.loaded.diagnostics.some((d) => /imports "spare", and there is no package folder spare beside it/.test(d.message)));
});

test("a clean composition plays 4 s: every part runs, and the element views are listed as not run", async () => {
  const r = await report();
  assert.deepEqual(r.diagnostics, []);
  assert.equal(r.target, "duo.js");
  assert.deepEqual(r.played, { seconds: 4, of: 4, seed: 0, inputs: 0, cut: null });
  assert.deepEqual(r.parts, [{ name: "lead", state: "running", at: null }, { name: "seq", state: "running", at: null }]);
  assert.deepEqual(r.views, NOT_RUN);
  assert.equal(exitOf(r), 0);
  assert.equal(format(r), [
    "running   lead",
    "running   seq",
    "not run   lead.view.face    custom element: only a browser runs it",
    "not run   lead.view.patch   custom element: only a browser runs it",
    "not run   seq.view.roll     custom element: only a browser runs it",
    "played 4 s, seed 0, no inputs: 0 errors, 3 views not run",
    "",
  ].join("\n"));
});

test("a push past max is N002 with its part and instant, and the part is stopped there", async () => {
  const r = await report({ keys: [SECOND_PUSH] });
  const [d] = r.diagnostics.filter((x) => x.severity === "error");
  assert.equal(d.code, "N002");
  assert.equal(d.source, "run");
  assert.equal(d.part, "seq");
  assert.equal(d.T, "5/4");
  assert.match(d.message, /events\.played: 2 records, and the runtime declares at most 1 per step/);
  assert.deepEqual(r.parts, [{ name: "lead", state: "running", at: null }, { name: "seq", state: "stopped", at: "5/4", code: "N002" }]);
  assert.equal(exitOf(r), 1);
  const rows = format(r).split("\n");
  assert.equal(rows[0], `keys/keys.runtime.js:7: N002 seq at T=5/4: ${d.message}`);
  assert.match(rows[1], /^  fix: push at most 1 a step/);
  assert.deepEqual(rows.slice(2, 4), ["stopped   seq    at T=5/4  N002", "running   lead"]);
  assert.equal(rows.at(-2), "played 4 s, seed 0, no inputs: 1 error, 3 views not run");
});

test("a play that ends before the fault is clean, so `seconds` is what was played", async () => {
  const r = await report({ keys: [SECOND_PUSH] }, { seconds: 1 });
  assert.deepEqual(codes(r), []);
  assert.deepEqual(r.played, { seconds: 1, of: 1, seed: 0, inputs: 0, cut: null });
  assert.equal(exitOf(r), 0);
});

test("the seed is the run's: a fault drawn from a part's stream repeats with its seed and moves with another", async () => {
  const faults = { keys: [["keys.runtime.js", "step: (s, { events }) => {", "step: (s, { events, rng }) => {\n    if (s.beat === 0 && rng() < 0.5) throw new Error(\"unlucky\");"]] };
  /** @type {string[]} */
  const seen = [];
  for (let seed = 0; seed < 8; seed++) seen.push(codes(await report(faults, { seed, seconds: 0.5 })).join());
  assert.deepEqual([...new Set(seen)].sort(), ["", "N004"]);
  const seed = seen.indexOf("N004");
  const again = await report(faults, { seed, seconds: 0.5 });
  assert.deepEqual(codes(again), ["N004"]);
  assert.equal(again.played?.seed, seed);
  assert.match(format(again), new RegExp(`played 0\\.5 s, seed ${seed}, no inputs: 1 error`));
});

test("a part whose init throws is stopped at init", async () => {
  const r2 = await report({ keys: [["keys.runtime.js", "init: (record) => ({ beat: 0,", "init: (record) => ({ beat: record.none.at,"]] });
  assert.deepEqual(codes(r2), ["N004"]);
  assert.deepEqual(r2.parts[1], { name: "seq", state: "stopped", at: null, code: "N004" });
  assert.match(format(r2), /^keys\/keys\.runtime\.js: N004 seq at init: /);
  assert.match(format(r2), /^stopped {3}seq {4}at init {2}N004$/m);
});

test("the page's H codes come beside the run's N codes: a read that fails is H016, as the page lists it", async () => {
  const r = await report({
    keys: [SECOND_PUSH, ["keys.ui.js", "beat: (s) => s.beat }", "beat: (s) => s.steps[10].key }"]],
  });
  assert.ok(codes(r).includes("N002"), format(r));
  assert.ok(codes(r).some((c) => c === "H016"), format(r));
  assert.equal(exitOf(r), 1);
});

test("render views are run on the snapshots of the play, and a view that fails late in the play is found", async () => {
  const root = fileURLToPath(new URL("../../../examples/render", import.meta.url));
  const packages = { pins: readPackageDir(join(root, "pins")), tag: readPackageDir(join(root, "tag")) };
  const glue = { path: "workbench.js", text: readFileSync(join(root, "workbench.js"), "utf8") };
  const clean = await play(await open({ glue, packages }, ENV), { seconds: 0.5 }, ENV);
  assert.deepEqual(clean.diagnostics.filter((d) => d.severity === "error"), [], format(clean));
  assert.ok(clean.views.length >= 3);
  assert.deepEqual(clean.views.filter((v) => !v.checked), []);
  assert.ok(clean.views.every((v) => v.kind === "render"));

  const render = Object.keys(packages.tag).find((p) => /export function render/.test(String(packages.tag[p])));
  assert.ok(render);
  const broken = { ...packages, tag: await edit(packages.tag, [[render, "export function render(snapshot) {", "export function render(snapshot) {\n  if (snapshot.T > 0.3) throw new Error(\"late\");"]]) };
  const late = await play(await open({ glue, packages: broken, roots: { tag: "somewhere/tag" } }, ENV), { seconds: 0.5 }, ENV);
  const w = late.diagnostics.filter((d) => d.code === "W001");
  assert.equal(w.length, 1, format(late));
  assert.equal(w[0].file, `somewhere/tag/${render}`);
  assert.equal(w[0].view, "plate.view.plate");
  assert.match(format(late), new RegExp(`^somewhere/tag/${render.replace(".", "\\.")}: W001 plate\\.view\\.plate's render threw`, "m"));
  assert.equal(exitOf(late), 1);
});

test("a composition that does not build is not played, and each file is named under its root", async () => {
  const r = await report({ glue: GLUE.replace("lead.in.note", "lead.in.nothing") });
  assert.equal(r.played, null);
  assert.deepEqual(r.parts, []);
  assert.equal(exitOf(r), 4);
  assert.match(format(r), /^duo\.js:\d+: B003 /);
  assert.match(format(r), /\nnot played: the workbench did not build \(1 error\)\n$/);
});

test("an imported package with no folder is a diagnostic naming it", async () => {
  const source = await duo();
  const r = await play(await open({ glue: source.glue, packages: { voice: source.packages.voice } }, ENV), {}, ENV);
  assert.equal(exitOf(r), 4);
  assert.match(format(r), /^LOAD the workbench file imports "keys", and there is no package folder keys beside it$/m);
  assert.equal(r.diagnostics[0].source, "file");
});

test("a message holds no module URL", async () => {
  const r = await report({ glue: GLUE.replace("import { keys }", "import { keyz as keys }") });
  assert.equal(exitOf(r), 4);
  assert.doesNotMatch(format(r), /data:text/);
});

test("a composition with no clock has no seconds: its instant at 0 is what is played", async () => {
  const demand = (/** @type {string} */ path) => [path, /clock: \(\) => \(\{ tick: 1 \/ \d+ \}\),/, "clock: () => ({ demand: true }),"];
  const source = await duo({ glue: GLUE.replace('workbench("duo")', 'workbench("duo").clock("none")') });
  for (const [name, path] of [["keys", "keys.runtime.js"], ["voice", "voice.runtime.js"]]) {
    const [, pattern, to] = demand(path);
    const from = /** @type {RegExp} */ (pattern).exec(String(source.packages[/** @type {"keys"} */ (name)][path]));
    assert.ok(from);
    source.packages[/** @type {"keys"} */ (name)] = await edit(source.packages[/** @type {"keys"} */ (name)], [[path, from[0], String(to)]]);
  }
  const r = await play(await open(source, ENV), {}, ENV);
  assert.deepEqual(r.diagnostics, []);
  assert.deepEqual(r.played, { seconds: null, of: null, seed: 0, inputs: 0, cut: null });
  assert.match(format(r), /\nplayed the instant at 0 \(the clock is "none"\), seed 0, no inputs: 0 errors, 3 views not run\n$/);
});

test("a play the caller's guard cuts short reports what ran, and is wall_guard", async () => {
  let frames = 0;
  const r = await report({}, { expired: () => ++frames > 30 });
  assert.equal(r.played?.cut, "wall_guard");
  assert.ok(Number(r.played?.seconds) > 0 && Number(r.played?.seconds) < 1, String(r.played?.seconds));
  assert.equal(exitOf(r), 3);
  assert.match(format(r), /\nplayed [\d.]+ s of 4 s \(cut by the wall guard\), seed 0, no inputs: 0 errors, 3 views not run\n$/);
});

test("the --json envelope: ok when the play ran, whatever it found; an error when it did not run or was cut", async () => {
  const found = await report({ keys: [SECOND_PUSH] });
  assert.deepEqual(envelope(found), { ok: true, result: found, warnings: [] });
  const unbuilt = await report({ glue: GLUE.replace("lead.in.note", "lead.in.nothing") });
  const e = /** @type {any} */ (envelope(unbuilt));
  assert.equal(e.ok, false);
  assert.equal(e.error.code, "does_not_build");
  assert.equal(e.error.exit, 4);
  assert.ok(e.error.remedy);
  assert.equal(e.result, unbuilt);
  const cut = /** @type {any} */ (envelope(await report({}, { expired: () => true })));
  assert.equal(cut.error.code, "wall_guard");
  assert.equal(cut.error.exit, 3);
});

const READS = "reads: { at: (s) => s.at, beat: (s) => s.beat } } },";

test("a Control that cannot write back is H011, as the page lists it when it mounts its controls", async () => {
  const control = `${READS}\n  controls: { gain: { kind: "number", label: "Gain", to: "param.nothing", value: 1, min: 0, max: 1 } },`;
  const r = await report({ keys: [["keys.ui.js", READS, control]] });
  assert.deepEqual(codes(r), ["H011"], format(r));
  assert.equal(r.diagnostics[0].severity, "warning");
  assert.equal(exitOf(r), 0);
});

test("what the face heard thrown outside the run is an error, as the page lists it, and each message once", async () => {
  /** @type {string[]} */
  const heard = ["unhandled: async boom", "unhandled: async boom", "late boom at data:text/javascript;base64,AAAA"];
  const quiet = await report({}, { seconds: 0.5, uncaught: () => [] });
  assert.deepEqual(codes(quiet), []);
  const r = await report({}, { seconds: 0.5, uncaught: () => heard });
  assert.deepEqual(r.diagnostics.map((d) => [d.code, d.source, d.message]), [["LOAD", "page", "unhandled: async boom"], ["LOAD", "page", "late boom at <module>"]]);
  assert.equal(exitOf(r), 1);
});

/** A duo whose voice package has no runtime. */
async function mute() {
  const source = await duo();
  const files = { ...source.packages.voice };
  const manifest = JSON.parse(String(files["wb-package.json"]));
  const runtime = manifest.entry.runtime;
  delete manifest.entry.runtime;
  delete manifest.files[runtime];
  delete manifest.tests;
  delete files[runtime];
  files["wb-package.json"] = JSON.stringify(manifest);
  return { ...source, packages: { ...source.packages, voice: files } };
}

test("BRMjlB: a composing file with a part whose package has no runtime builds with a warning, and is not played", async () => {
  const r = await play(await open(await mute(), ENV), {}, ENV);
  assert.deepEqual(r.diagnostics.map((d) => [d.code, d.severity]), [["LOAD", "warning"]]);
  assert.equal(r.played, null);
  assert.deepEqual(r.unrunnable, ["voice"]);
  assert.match(format(r), /\nnot played: package voice has no runtime\n$/);
  assert.equal(exitOf(r), 4);
  assert.match(/** @type {any} */ (envelope(r)).error.message, /package voice has no runtime/);
  const checked = await check(await mute(), {}, ENV);
  assert.deepEqual(checked.diagnostics.filter((d) => d.severity === "error"), []);
  assert.match(formatCheck(checked), /^not played duo\.js: package voice has no runtime$/m);
  assert.equal(checkExit(checked), 0);
});

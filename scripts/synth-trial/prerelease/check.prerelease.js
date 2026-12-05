// The checker against the reference leg and against broken copies of it. Each broken copy runs only the stage its
// rule belongs to (checkLeg's `only`), so the suite stays quick; the reference runs every stage once.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { checkLeg } from "../checker/leg.js";
import { main } from "../check.js";
import { legWith, cleanLegs } from "../leg-fixture.js";

after(cleanLegs);

test("the reference leg checks clean in every stage, with the kit gaps and the Math.sin note said", async () => {
  const r = await checkLeg(await legWith());
  assert.deepEqual(r.violations, []);
  assert.ok(r.gaps.some((g) => g.id === "G1"), "live audio is a standing gap");
  assert.ok(!r.gaps.some((g) => g.id === "G2"), "the host runs declared actions now (the Run view's Actions section), so that is no longer a gap");
  assert.ok(r.notes.some((n) => /Math\.sin/.test(n)));
  assert.ok(Number(r.measured.renderMs) < 2000);
  assert.deepEqual(r.measured.knobs, { declared: 9, changedTheSound: 9 });
});

/** @type {Array<{ name: string, code: string, only: string[], edits: import("../leg-fixture.js").Edit[], also?: string[], budget?: { renderMs?: number, actionMs?: number } }>} */
const BROKEN = [
  { name: "an example whose Grammar refuses it", code: "T701", only: ["pair"], edits: [["synth/examples/fmPair.js", '.operator("m", { ratio: 3,', '.operator("m", { ratio: -3,']] },
  { name: "a manifest that lacks a named example", code: "T702", only: ["manifest"], edits: [["synth/wb-package.json", (t) => { const m = JSON.parse(t); m.examples = m.examples.filter((/** @type {string} */ e) => e !== "examples/feedback.js"); return JSON.stringify(m, null, 2); }]] },
  { name: "a render that does not clamp", code: "T704", only: ["shape"], edits: [["synth/render.js", "out[t] = Math.max(-1, Math.min(1, MASTER * mix));", "out[t] = MASTER * mix * 40;"]] },
  { name: "feedback at half its definition", code: "T709", only: ["feedback"], edits: [["synth/render.js", "let m = ops[i].feedback * s.prev;", "let m = ops[i].feedback * 0.5 * s.prev;"]] },
  { name: "a render over a 1 ms budget", code: "T714", only: ["budget"], budget: { renderMs: 1 }, edits: [] },
  { name: "a modulator of level 2 where the pair is prescribed 1", code: "T706", only: ["pair"], edits: [["synth/examples/fmPair.js", '.operator("m", { ratio: 3, level: 1,', '.operator("m", { ratio: 3, level: 2,']] },
  { name: "the rewired Program wired as the pair is", code: "T707", only: ["rewired"], edits: [["synth/examples/fmRewired.js", '.modulate({ from: "m", to: "c" })', '.modulate({ from: "m", to: "a" })']] },
  { name: "a release three times too slow", code: "T708", only: ["envelope"], edits: [["synth/render.js", "coefficient(o.e.release, rate)", "coefficient(o.e.release * 3, rate)"]] },
  { name: "stealing the newest voice instead of the oldest", code: "T710", only: ["stealing"], edits: [["synth/render.js", "if (voices.length >= limit) voices.shift();", "if (voices.length >= limit) voices.pop();"]] },
  { name: "noise that differs between two renders", code: "T705", only: ["determinism"], edits: [["synth/render.js", "out[t] = Math.max(-1, Math.min(1, MASTER * mix));", "out[t] = Math.max(-1, Math.min(1, MASTER * mix + Math.random() * 1e-6));"]] },
  { name: "a WAV header that says 8 bits", code: "T712", only: ["action"], edits: [["synth/export.js", "view.setUint16(34, 16, true)", "view.setUint16(34, 8, true)"]] },
  { name: "an export whose length ignores the sample rate", code: "T713", only: ["rate"], edits: [["synth/render.js", "frames: Math.ceil(end * rate)", "frames: Math.ceil(end * 44100)"]] },
  { name: "a file that can reach the network", code: "T715", only: ["scan"], edits: [["synth/export.js", (t) => `${t}\nexport const upload = (bytes) => fetch("https://example.com", { method: "POST", body: bytes });\n`]] },
  { name: "a voice list that keeps the oldest notes", code: "T711", only: ["runtime"], edits: [["synth/synth.runtime.js", "voices.slice(voices.length - limit + 1)", "voices.slice(0, limit - 1)"]] },
  { name: "one knob only", code: "T716", only: ["controls"], edits: [["synth/synth.ui.js", "Object.keys(record.operator).flatMap(", "Object.keys(record.operator).slice(0, 1).flatMap("], ["synth/synth.ui.js", "Object.keys(KNOBS).map(", '["ratio"].map(']] },
  { name: "a view that draws no waveform", code: "T717", only: ["view"], edits: [["synth/view.js", "export function render(snapshot) {", 'export function render(snapshot) {\n  return "<div>sound</div>";']] },
  { name: "no refusal of a cycle in the manifest", code: "T718", only: ["manifest"], edits: [["synth/wb-package.json", (t) => { const m = JSON.parse(t); delete m.refusals; return JSON.stringify(m, null, 2); }]] },
  { name: "a sample buffer kept in the run's state", code: "T719", only: ["runtime"], edits: [
    ["synth/synth.dialect.js", 'start: "f64" }), 8) }', 'start: "f64" }), 8), buffer: list("f64", 4096) }'],
    ["synth/synth.runtime.js", "init: () => ({ voices: [] })", "init: () => ({ voices: [], buffer: new Array(4096).fill(0) })"],
    ["synth/synth.runtime.js", "return { voices };", "return { voices, buffer: s.buffer };"],
  ] },
  { name: "a render.js that exports another name", code: "T703", only: ["render"], edits: [["synth/render.js", "export function render(", "function render("], ["synth/render.js", (t) => `${t}\nexport { render as renderNotes };\n`]] },
  { name: "a workbench file that shows nothing there is", code: "T720", only: ["glue"], edits: [["workbench.js", ".show(patch)", ".show(nothing)"]] },
  { name: "a REPORT.md without its live audio section", code: "T730", only: ["report"], edits: [["REPORT.md", "## Live audio", "## Elsewhere"]] },
];

for (const b of BROKEN) {
  test(`broken: ${b.name} is ${b.code}`, async () => {
    const r = await checkLeg(await legWith(b.edits), { only: b.only, ...(b.budget ? { budget: b.budget } : {}) });
    const codes = [...new Set(r.violations.map((v) => v.code))];
    assert.deepEqual(codes, [b.code, ...(b.also ?? [])].sort(), r.violations.map((v) => `${v.code} ${v.message}`).join("\n"));
  });
}

test("broken: no package folder, or two, is T700 and nothing else is judged", async () => {
  const empty = mkdtempSync(join(tmpdir(), "synth-empty-"));
  assert.deepEqual((await checkLeg(empty)).violations.map((v) => v.code), ["T700"]);
  const dir = await legWith();
  cpSync(join(dir, "synth"), join(dir, "synth2"), { recursive: true });
  assert.deepEqual((await checkLeg(dir)).violations.map((v) => v.code), ["T700"]);
});

test("the CLI exits 1 with each violation, the kit gaps and a log line; 2 for a bad invocation; 4 for a missing folder", async () => {
  const empty = mkdtempSync(join(tmpdir(), "synth-empty-"));
  const log = join(empty, "log.jsonl");
  /** @type {string[]} */
  const out = [];
  /** @type {string[]} */
  const err = [];
  const io = { log, out: (/** @type {string} */ l) => out.push(l), err: (/** @type {string} */ l) => err.push(l) };
  assert.equal(await main([empty], io), 1);
  assert.match(out.join("\n"), /T700/);
  assert.match(out.join("\n"), /kit gap G1/);
  assert.match(out.join("\n"), /1 violation$/);
  const line = JSON.parse(readFileSync(log, "utf8").trim());
  assert.deepEqual([line.clean, line.codes], [false, ["T700"]]);
  assert.equal(await main([], io), 2);
  assert.equal(await main([join(empty, "nope")], io), 4);
});

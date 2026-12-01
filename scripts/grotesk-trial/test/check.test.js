import test from "node:test";
import assert from "node:assert/strict";
import { checkLeg } from "../checker/leg.js";
import { REFERENCE, makeLeg, dropLeg } from "../leg-fixture.js";

/** The codes a check found, and its result, on a leg with edits. @param {import("../leg-fixture.js").Edits} [edits] @param {{ remove?: string[], write?: Record<string, string> }} [o] */
async function run(edits, o) {
  const dir = await makeLeg(edits, o);
  try {
    const r = await checkLeg(dir);
    return { r, codes: r.violations.map((v) => v.code), gaps: r.gaps.map((g) => g.code) };
  } finally { await dropLeg(dir); }
}

const ui = "grotesk/grotesk.ui.js";
const runtime = "grotesk/grotesk.runtime.js";
const exporter = "grotesk/grotesk-export.js";
const word = "grotesk/grotesk-word.js";
const specimen = "grotesk/grotesk-specimen.js";

test("the reference leg checks clean, with no kit gap", async () => {
  const r = await checkLeg(REFERENCE);
  assert.deepEqual(r.violations, []);
  assert.deepEqual(r.gaps.map((g) => g.code), []);
  assert.equal(r.measured.glyphs, 7);
  assert.ok(Number(r.measured.grips) >= 2);
  assert.deepEqual(r.reported.length, 1);
});

test("G100: no workbench.js", async () => {
  const { codes } = await run({}, { remove: ["workbench.js"] });
  assert.deepEqual(codes.filter((c) => c === "G100"), ["G100"]);
});

test("G101: a workbench that does not build is listed with the kit's own code", async () => {
  const { r, codes } = await run({ "workbench.js": [[".metrics(", ".metrix("]] });
  assert.ok(codes.includes("G101"));
  assert.match(r.violations.find((v) => v.code === "G101")?.message ?? "", /metrix|B00\d/);
});

test("G102: a network call in a package file", async () => {
  const { r, codes } = await run({ [exporter]: [["const unicodeOf", 'const net = () => fetch("https://example.org/x");\nconst unicodeOf']] });
  assert.deepEqual(codes, ["G102"]);
  assert.match(r.violations[0]?.message ?? "", /fetch/);
});

test("G102: a Node built-in", async () => {
  const { codes } = await run({ [exporter]: [["const unicodeOf", 'const fs = require("node:fs");\nconst unicodeOf']] });
  assert.ok(codes.includes("G102"));
});

test("G110: no text Control", async () => {
  const { codes } = await run({
    [ui]: [['  controls: { word: { kind: "text", label: "Word", max: 24, value: "hand", to: "arg.sans.word:0" } },\n', ""]],
    "workbench.js": [["    .wire(page.out.word, sans.in.word)\n", ""]],
  });
  assert.ok(codes.includes("G110"));
});

test("G112: a view that draws no path", async () => {
  const { codes } = await run({ [specimen]: [["<path d=", "<rect d="]], [word]: [["<path d=", "<rect d="]] });
  assert.ok(codes.includes("G112"));
});

test("G113: a word view that ignores the typed word", async () => {
  const { codes } = await run({ [word]: [["for (const ch of state.word)", 'for (const ch of "hand")']] });
  assert.deepEqual(codes, ["G113"]);
});

test("G120: no Grip", async () => {
  const { codes } = await run({ [ui]: [[/* both Grips */ '  grips: {\n    stem: { kind: "length", at: (s) => [100 + 70 + s.stem, 800 - s.xHeight / 2], axis: () => [1, 0], to: (s) => s.stemAt, label: "stem width" },\n    roundness: { kind: "length", at: (s) => [200 + 400 * s.roundness, 940], axis: () => [400, 0], to: (s) => s.roundnessAt, label: "roundness" },\n  },\n', ""]] });
  assert.ok(codes.includes("G120"));
});

test("G120: one Grip is not two", async () => {
  const { codes } = await run({ [ui]: [['    roundness: { kind: "length", at: (s) => [200 + 400 * s.roundness, 940], axis: () => [400, 0], to: (s) => s.roundnessAt, label: "roundness" },\n', ""]] });
  assert.deepEqual(codes, ["G120"]);
});

test("G122: a stem width the Grip cannot write back (a name, not a literal)", async () => {
  const { codes } = await run({ "workbench.js": [["stem: 84", "stem: STEM"], ["export default () => {", "const STEM = 84;\nexport default () => {"]] });
  assert.ok(codes.includes("G122"), codes.join());
});

test("G123 and G141: an outline that ignores the stem width", async () => {
  const { codes } = await run({ [runtime]: [["const { xHeight, capHeight, stem: S, contrast, roundness } = face;", "const { xHeight, capHeight, contrast, roundness } = face;\n  const S = 84;"]] });
  assert.ok(codes.includes("G123"), codes.join());
  assert.ok(codes.includes("G141"), codes.join());
});

test("G130: no action", async () => {
  const { codes } = await run({
    [ui]: [['  actions: { glyphs: { label: "Export .glyphs", module: "./grotesk-export.js", export: "exportGlyphs", gives: "file" } },\n', ""]],
    "grotesk/wb-package.json": [[',\n    "grotesk-export.js"\n  ]', "\n  ]"]],
  });
  assert.ok(codes.includes("G130"));
});

test("G131: an action that throws", async () => {
  const { codes } = await run({ [exporter]: [["export function exportGlyphs({ state, record }) {", 'export function exportGlyphs({ state, record }) {\n  throw new Error("no font");']] });
  assert.ok(codes.includes("G131"));
});

test("G132: a file that is not .glyphs", async () => {
  const { codes } = await run({ [exporter]: [["${record.name}.glyphs", "${record.name}.txt"]] });
  assert.ok(codes.includes("G132"));
});

test("G133: an export that is JSON, not a plist", async () => {
  const { codes } = await run({ [exporter]: [["return { name:", "return { name: `${record.name}.glyphs`, type: \"text/plain\", bytes: new TextEncoder().encode(JSON.stringify(state.glyphs)) };\n  return { name:"]] });
  assert.ok(codes.includes("G133"));
});

test("G135: a glyph whose path is not closed", async () => {
  const { codes } = await run({ [exporter]: [["closed = 1;", "closed = 0;"]] });
  assert.ok(codes.includes("G135"));
});

test("G134: fewer than six glyphs", async () => {
  const { codes } = await run({ "workbench.js": [['    .glyph("o").bowl({ x: 70, width: 440, height: "x" })\n    .glyph("b").stem({ x: 70, height: "cap" }).bowl({ x: 70, width: 440, height: "x" })\n    .glyph("d").bowl({ x: 70, width: 440, height: "x" }).stem({ x: 510, edge: "right", height: "cap" });', '    .glyph("o").bowl({ x: 70, width: 440, height: "x" });']] });
  assert.ok(codes.includes("G134"));
});

test("G150: no table and no interpolation check", async () => {
  const { codes } = await run({ [ui]: [['  tiles: {\n    metrics: { title: "Metrics", body: [\n      { kind: "table", label: "Glyph metrics", rows: "glyphs", columns: ["name", "advance", "nodes", "contours"] },\n    ] },\n  },\n', ""]] });
  assert.ok(codes.includes("G150"));
});

test("G160: no REPORT.md", async () => {
  const { codes } = await run({}, { remove: ["REPORT.md"] });
  assert.deepEqual(codes, ["G160"]);
});

test("G160: a report missing a section", async () => {
  const { r } = await run({}, { write: { "REPORT.md": "# Report\n\n## What I built\n\nx\n" } });
  const v = r.violations.find((x) => x.code === "G160");
  assert.match(v?.message ?? "", /Kit gaps/);
});

// Changed 2026-12-01 (leaf REPtl4): the run now sends a rebuilt part its state Controls' last records again (kit/run/held.js),
// so a word kept in state only survives a Grip's write-back and KG02 is no longer listed; it stays in the checker as a
// regression detector, and this case is its guard.
test("KG02 retired: a word kept in state only survives a Grip's rebuild", async () => {
  const { codes, gaps } = await run({
    [ui]: [[', to: "arg.sans.word:0"', ""]],
  });
  assert.deepEqual(codes, []);
  assert.deepEqual(gaps, []);
});

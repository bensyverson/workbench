// The roll trial's checker, both ways: the reference solution checks clean, and each rule fires on a copy of it with
// that one thing wrong. The static rules (the retired picture path) are asserted alone where a full check would add
// nothing, so this file stays quick.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { checkLeg, REPORT_SECTIONS } from "../checker/leg.js";
import { retiredIn } from "../checker/retired.js";
import { main, EXIT } from "../check.js";

const at = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const REFERENCE = at("../fixtures/reference");
const HASH = at("../../pkg/hash.js");

/** A leg folder holding the reference and a report, with `edit` applied and the package rehashed. @param {(dir: string) => void} [edit] */
function leg(edit) {
  const dir = mkdtempSync(join(tmpdir(), "roll-trial-leg-"));
  cpSync(REFERENCE, dir, { recursive: true });
  writeFileSync(join(dir, "REPORT.md"), REPORT_SECTIONS.map((s) => `## ${s}\n`).join("\n"));
  edit?.(dir);
  execFileSync(process.execPath, [HASH, join(dir, "roll")]);
  return dir;
}
/** Replaces `from`, which the file must hold, with `to`. @param {string} file @param {string} from @param {string} to @returns {(dir: string) => void} */
const swap = (file, from, to) => (dir) => {
  const p = join(dir, file);
  const text = readFileSync(p, "utf8");
  assert.ok(text.includes(from), `${file} holds ${from}`);
  writeFileSync(p, text.replace(from, to));
};
/** Checks a leg with an edit, and removes it. @param {(dir: string) => void} [edit] */
async function checked(edit) {
  const dir = leg(edit);
  try { return await checkLeg(dir); } finally { rmSync(dir, { recursive: true, force: true }); }
}
/** The error codes of a check, with the messages for a failed assertion. @param {Awaited<ReturnType<typeof checked>>} r */
const codes = (r) => r.diagnostics.filter((d) => d.severity === "error").map((d) => d.code);
const said = (/** @type {Awaited<ReturnType<typeof checked>>} */ r) => r.diagnostics.map((d) => `${d.file}:${d.line} ${d.code} ${d.message}`).join("\n");

test("the reference solution checks clean, and the fuzzer had something to send to the example and the glue", async () => {
  const r = await checked();
  assert.deepEqual(codes(r), [], said(r));
  assert.equal(r.ok, true);
  const example = /** @type {any} */ (r.measured["examples/scale.js"]);
  const glue = /** @type {any} */ (r.measured.glue);
  for (const m of [example, glue]) {
    assert.equal(m.fuzz.failure, null);
    assert.ok(m.fuzz.interactions >= 100 && m.fuzz.renders > 100, JSON.stringify(m.fuzz));
  }
  assert.ok(r.notes.some((n) => /fuzzed \d+ interactions \(seed 1\)/.test(n)), r.notes.join("\n"));
});

test("a package that does not load clean fails with the kit's own code, in the package's file", async () => {
  const r = await checked(swap("roll/roll.ui.js", "controls: {", "controles: {"));
  assert.deepEqual(codes(r), ["K011"], said(r));
  assert.match(r.diagnostics[0].message, /roll\.ui\.js failed to import.*U001 controles/s);
});

test("the render check at load fails the leg: an enabled Grip with no handle in the markup", async () => {
  const r = await checked(swap("roll/roll-grid.js", "${handles}", ""));
  assert.ok(codes(r).includes("W004"), said(r));
});

test("T118: a render that throws only after an interaction is found by the seeded fuzzer", async () => {
  const r = await checked(swap("roll/roll-bar.js", "  return `", '  if (snapshot.state.scroll > 40) throw new Error("planted: far along");\n  return `'));
  assert.ok(codes(r).length > 0 && codes(r).every((c) => c === "T118"), said(r));
  assert.match(r.diagnostics[0].message, /fuzz failed \(seed 1\).*planted: far along/s);
});

test("T100, T101 and T111: no package folder, no example listed, no workbench.js", async () => {
  assert.deepEqual(codes(await checked((d) => { cpSync(join(d, "roll"), join(d, "roll2"), { recursive: true }); })).slice(0, 1), ["T100"]);
  const none = await checked(swap("roll/wb-package.json", '"examples/scale.js"\n  ],', '],'));
  assert.ok(codes(none).includes("T101"), said(none));
  const glueless = await checked((d) => rmSync(join(d, "workbench.js")));
  assert.deepEqual(codes(glueless), ["T111"], said(glueless));
});

test("T112 and T113: a glue with no part of the package, and one that places no view of it", async () => {
  const other = await checked((d) => writeFileSync(join(d, "workbench.js"), 'import { compose } from "kit/compose";\n\nexport default () => compose("empty");\n'));
  assert.ok(codes(other).includes("T112") || codes(other).includes("T111"), said(other));
  const hidden = await checked(swap("workbench.js", ".show(part)", ""));
  assert.ok(codes(hidden).includes("T113"), said(hidden));
});

test("T115 and T105: a UI with no view, and one that declares nothing a person can play", async () => {
  const blind = await checked((d) => {
    swap("roll/roll.ui.js", 'views: {\n    grid: { render: "./roll-grid.js", label: "Roll", frame: "grid" },\n    bar: { render: "./roll-bar.js", label: "Scroll" },\n  },\n  layout: split("column", [6, 1], "grid", "bar"),', "")(d);
    swap("roll/roll.ui.js", "  grips: {\n    length: { each: \"notes\", kind: \"length\", at: (n, s) => [n.start + n.length - s.scroll, n.pitch + 0.5], axis: () => [1, 0], to: (n) => n.at, label: \"length\" },\n  },\n", "")(d);
    swap("roll/roll.ui.js", "defineUI, split", "defineUI")(d);
    swap("roll/wb-package.json", '"roll-bar.js",\n    "roll-grid.js"\n  ', "")(d);
  });
  assert.ok(codes(blind).includes("T115"), said(blind));
  const mute = await checked((d) => {
    writeFileSync(join(d, "roll/roll.ui.js"), 'import { defineUI } from "kit/define";\nimport { roll } from "./roll.grammar.js";\n\nexport const rollUI = defineUI(roll, { views: { bar: { render: "./roll-bar.js" } } });\n');
    writeFileSync(join(d, "roll/roll-bar.js"), "export function render() {\n  return `<p>roll</p>`;\n}\n");
    swap("roll/wb-package.json", ',\n    "roll-grid.js"', "")(d);
    swap("workbench.js", ".wire(page.out.cell, part.in.cell)\n    .wire(page.out.scroll, part.in.scroll)\n    ", "")(d);
  });
  assert.ok(codes(mute).includes("T105"), said(mute));
});

test("T130: REPORT.md missing, or short a section", async () => {
  const gone = await checked((d) => rmSync(join(d, "REPORT.md")));
  assert.deepEqual(codes(gone), ["T130"], said(gone));
  const short = await checked((d) => writeFileSync(join(d, "REPORT.md"), "## Difficulty\n"));
  assert.deepEqual(codes(short), ["T130"], said(short));
  assert.match(short.diagnostics[0].message, /Gaps/);
});

test("a custom element view is not run by the kit, and the check says so", async () => {
  const r = await checked((d) => {
    swap("roll/roll.ui.js", 'bar: { render: "./roll-bar.js", label: "Scroll" }', 'bar: { element: "roll-bar", module: "./roll-bar.js", label: "Scroll" }')(d);
    writeFileSync(join(d, "roll/roll-bar.js"), 'customElements.define("roll-bar", class extends HTMLElement {});\n');
  });
  assert.deepEqual(codes(r), [], said(r));
  assert.ok(r.notes.some((n) => /'bar' is a custom element.*not run/.test(n)), r.notes.join("\n"));
});

// The retired picture path: each rule on the reference with that one declaration added. The kit refuses these itself
// when it loads; the trial's code says which rule of the hand-in was broken.
const RETIRED = [
  { code: "T120", file: "roll/roll.dialect.js", from: 'out: { head: { seam: "f64", from: "head", note: "the playhead\'s beat" } },', to: 'out: { head: { seam: "f64", from: "head" }, picture: { seam: "Draw<64>@grid", from: "head" } },' },
  { code: "T121", file: "workbench.js", from: ".show(part);", to: '.show(layer("both", part.out.head, part.out.head));' },
  { code: "T122", file: "roll/roll.ui.js", from: "controls: {", to: 'stage: { element: "roll-stage", module: "./roll-bar.js" },\n  controls: {' },
  { code: "T123", file: "roll/roll.ui.js", from: "controls: {", to: 'tiles: { head: { title: "head", place: { split: "right" }, body: [{ kind: "stat", label: "head", value: "head" }] } },\n  controls: {' },
];

for (const rule of RETIRED) {
  test(`${rule.code}: the reference with that one retired declaration fails`, async () => {
    const r = await checked(swap(rule.file, rule.from, rule.to));
    const mine = r.diagnostics.filter((d) => /^T12/.test(d.code));
    assert.deepEqual(mine.map((d) => d.code), [rule.code], said(r));
    assert.equal(mine[0].file, rule.file);
    assert.ok(mine[0].line > 1);
    assert.equal(r.ok, false);
  });
}

test("the retired rules read declarations, not words: comments, strings of prose and ordinary names pass", () => {
  const free = [
    "// a Draw<64> list, a layer(a, b), a stage: {} and tiles with a place",
    'export const x = { stage: "attack", layer: 2, place: 3, label: "Draw", note: "Draw the notes" };',
    "export const y = (layer) => layer + 1;",
    'export const z = defineUI(g, { tiles: { place: { title: "place", body: [] } }, views: { v: { reads: { stage: (s) => s.stage } } } });',
  ].join("\n");
  assert.deepEqual(retiredIn("a.js", free, { glue: false }), []);
  assert.deepEqual(retiredIn("workbench.js", '// layer("a", b)\nexport default () => compose("x").part(a).show(stack(a.view.v, b.view.v));\n', { glue: true }), []);
  assert.deepEqual(retiredIn("workbench.js", "export default () => c.show(a.out.view, b.out.view);\n", { glue: true }).map((d) => d.code), ["T121"]);
  assert.deepEqual(retiredIn("a.js", "const = ;", { glue: false }), [], "a file that does not parse is the kit's to report");
});

test("the CLI: --help, a missing folder, a bad invocation, and a logged run", async () => {
  const quiet = console.log, err = console.error;
  /** @type {string[]} */
  const lines = [];
  console.log = console.error = (/** @type {unknown} */ m) => { lines.push(String(m)); };
  const base = mkdtempSync(join(tmpdir(), "roll-trial-cli-"));
  const before = process.env.ROLL_TRIAL_LOG;
  try {
    process.env.ROLL_TRIAL_LOG = join(base, "log.jsonl");
    assert.equal(await main(["--help"]), EXIT.ok);
    assert.equal(await main([]), EXIT.usage);
    assert.equal(await main([join(base, "nope")]), EXIT.target);
    assert.equal(await main([base]), EXIT.violations);
    const logged = readFileSync(join(base, "log.jsonl"), "utf8").trim().split("\n").map((l) => JSON.parse(l));
    assert.equal(logged.length, 4);
    assert.ok(logged[3].codes.includes("T100"));
    assert.match(lines.join("\n"), /W… kit\/view's render check/);
  } finally {
    console.log = quiet;
    console.error = err;
    if (before === undefined) delete process.env.ROLL_TRIAL_LOG; else process.env.ROLL_TRIAL_LOG = before;
    rmSync(base, { recursive: true, force: true });
  }
});

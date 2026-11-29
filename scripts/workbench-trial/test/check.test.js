// The workbench trial's checker on its two reference solutions (fixtures/reference: the same workbench as a glue and
// as a one-file workbench Program) and on copies with one thing wrong each, so the clean legs are seen to pass, the
// two forms are seen to compose one record, and every trial code is seen to fire.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { readPackageDir } from "../../pkg/dir.js";
import { checkLeg, loadForm, recordProblems, importProblems, shapeOf, CheckTargetError, CODES, TASK } from "../checker/leg.js";
import { main, EXIT } from "../check.js";
import { FROZEN, PACKAGES } from "../setup.js";
import { leg, checked, codes, reference } from "../leg-fixture.js";

const packages = Object.fromEntries(PACKAGES.map((n) => [n, readPackageDir(join(FROZEN, n))]));
/** A composed record without its calls' line numbers. @param {any} c */
const comparable = (c) => JSON.parse(JSON.stringify(c, (k, v) => (k === "line" ? undefined : v)));
/** @param {string} from @param {string} to */
const swap = (from, to) => (/** @type {string} */ t) => { assert.ok(t.includes(from), `the reference holds ${from}`); return t.replace(from, to); };

test("each form's reference solution checks clean, and the play measures the task's workbench", async () => {
  for (const form of /** @type {const} */ (["glue", "dialect"])) {
    const r = await checked(form);
    assert.deepEqual(r.diagnostics, [], form);
    assert.equal(r.ok, true);
    assert.deepEqual(r.measured.signals, [0.9, 0, 0]);
    assert.deepEqual(r.measured.depths, { lead: 5, pad: 5, bass: 5 });
    assert.deepEqual(/** @type {any[]} */ (r.measured.cutoffs).map((c) => c.after), [{ lead: 900, pad: 600, bass: 150 }, { lead: 900, pad: 1000, bass: 150 }, { lead: 900, pad: 1000, bass: 1100 }]);
    assert.equal(r.measured.levelAfter, 2);
  }
});

test("the two reference solutions compose the same record", async () => {
  const glue = await loadForm(reference("glue"), "glue", packages);
  const dialect = await loadForm(reference("dialect"), "dialect", packages);
  assert.deepEqual(glue.diagnostics, []);
  assert.deepEqual(dialect.diagnostics, []);
  assert.deepEqual(comparable(dialect.loaded.composed), comparable(glue.loaded.composed));
  assert.deepEqual(shapeOf(glue.loaded.composed.layout), { kind: "split", direction: "row", shares: [0.75, 0.25], items: [
    { kind: "split", direction: "column", shares: [0.333333, 0.333333, 0.333333], items: [{ kind: "stack", items: ["lead.face", "mix.meter"] }, "pad.face", "bass.face"] },
    { kind: "tabs", items: ["seq.roll", "mix.strip", "generated:controls"] },
  ] });
});

test("an edge written with an offset, and one written the other way round, place the meter as the anchored one does", async () => {
  const anchored = '{ scale: 20, anchor: ["max", "min"] }';
  assert.deepEqual(await codes("glue", { text: swap(anchored, "{ scale: 20, offset: [60, 0] }") }), []);
  assert.deepEqual(await codes("dialect", { text: swap(`.edge(mix.frame.cell, lead.frame.face, ${anchored})`, ".edge(lead.frame.face, mix.frame.cell, { scale: 0.05, offset: [-3, 0] })") }), []);
});

test("each trial code fires on a reference with that one thing wrong", async () => {
  /** @type {Array<[string, "glue" | "dialect", Parameters<typeof leg>[1], string[]]>} */
  const cases = [
    ["a package's file changed", "glue", { dir: (d) => writeFileSync(join(d, "voice/README.md"), "changed\n") }, ["T301"]],
    ["a package's file removed", "dialect", { dir: (d) => unlinkSync(join(d, "keys/keys-roll.js")) }, ["T301"]],
    ["a helper module beside the file", "dialect", { dir: (d) => writeFileSync(join(d, "helper.js"), "export const n = 1;\n") }, ["T302"]],
    ["an import of a Node module", "glue", { text: (t) => `import { readFileSync } from "node:fs";\n${t}` }, ["T303"]],
    ["the other form's module", "glue", { text: swap('import { compose, page, split, stack, tabs } from "kit/compose";', 'import { compose, page, split, stack, tabs } from "kit/compose";\nimport { workbench } from "workbench";') }, ["T303"]],
    ["the mixer under another name", "dialect", { text: swap('mixer("mix")', 'mixer("desk")') }, ["T311"]],
    ["a cutoff that starts elsewhere", "glue", { text: swap("value: 600", "value: 700") }, ["T312"]],
    ["a step left out", "dialect", { text: swap(".step(72, 0.5)", "") }, ["T313"]],
    ["two voices on each other's channels", "glue", { text: (t) => swap("bass.out.signal, mix.in.c", "bass.out.signal, mix.in.b")(swap("pad.out.signal, mix.in.b", "pad.out.signal, mix.in.c")(t)) }, ["T321", "T326"]],
    ["the sequencer playing the pad too", "dialect", { text: swap("    .wire(page.out.depth, lead.in.depth)", '    .wire(seq.out.played, pad.in.note, { rename: { key: "pitch", velocity: "level" } })\n    .wire(page.out.depth, lead.in.depth)') }, ["T322"]],
    ["the depth not carried to the pad", "glue", { text: swap("    .wire(page.out.depth, pad.in.depth)\n", "") }, ["T323", "T352"]],
    ["the level not carried to the mixer", "dialect", { text: swap("    .wire(page.out.level, mix.in.level)\n", "") }, ["T324", "T352"]],
    ["a voice with no cutoff of its own", "glue", { text: swap('voice("bass").param("cutoff", { value: 150, min: 20, max: 2000 })', 'voice("bass")') }, ["T312", "T325"]],
    ["a wire the task does not ask for", "dialect", { text: swap("    .edge(", "    .wire(mix.out.mix, pad.param.cutoff)\n    .edge(") }, ["T326", "T351"]],
    ["no clock declared", "glue", { text: swap('    .clock("display")\n', "") }, ["T332"]],
    ["the columns' widths swapped", "dialect", { text: swap('"row", [3, 1]', '"row", [1, 3]') }, ["T341"]],
    ["the tabs in another order", "glue", { text: swap('tabs(seq.view.roll, mix.view.strip, "controls")', 'tabs(mix.view.strip, seq.view.roll, "controls")') }, ["T341"]],
    ["the meter at half the size", "dialect", { text: swap("scale: 20", "scale: 10") }, ["T342"]],
    ["the meter in the top left corner", "glue", { text: swap('anchor: ["max", "min"]', 'anchor: "min"') }, ["T342"]],
    ["the sequencer wired to nothing", "glue", { text: swap('    .wire(seq.out.played, lead.in.note, { rename: { key: "pitch", velocity: "level" } })\n', "") }, ["T322", "T351"]],
    ["a report without two sections", "dialect", { dir: (d) => writeFileSync(join(d, "REPORT.md"), readFileSync(join(d, "REPORT.md"), "utf8").replace("**Gaps**", "**Holes**").replace("**What I guessed**", "") ) }, ["T360"]],
  ];
  const fired = new Set();
  for (const [label, form, edit, expect] of cases) {
    const got = await codes(form, edit);
    assert.deepEqual(got, expect, label);
    for (const c of got) fired.add(c);
  }
  // T300 and T331 have tests of their own below; every other code is in the table
  assert.deepEqual([...fired, "T300", "T331"].sort(), Object.keys(CODES).sort());
});

test("a file that does not build is T300 beside the kit's own diagnostic at its line, in both forms", async () => {
  const glue = await checked("glue", { text: swap("lead.out.signal, mix.in.a", "lead.out.sgnal, mix.in.a") });
  assert.deepEqual(glue.diagnostics.map((d) => d.code), ["S111", "T300"]);
  assert.match(reference("glue").split("\n")[glue.diagnostics[0].line - 1], /lead\.out\.signal, mix\.in\.a/);
  const dialect = await checked("dialect", { text: swap("lead.out.signal, mix.in.a", "lead.out.sgnal, mix.in.a") });
  assert.deepEqual(dialect.diagnostics.map((d) => d.code), ["S111", "T300"]);
  assert.match(reference("dialect").split("\n")[dialect.diagnostics[0].line - 1], /lead\.out\.signal, mix\.in\.a/);
  assert.deepEqual(await codes("dialect", { dir: (d) => unlinkSync(join(d, "workbench.js")) }), ["T300"]);
  // a rename left off is the kit's to refuse, with the consumer's missing field named
  assert.deepEqual(await codes("glue", { text: swap(', { rename: { key: "pitch", velocity: "level" } }', "") }), ["S202", "T300"]);
});

test("T331: a record whose clock is not the display (the packages all tick, so the kit refuses such a file first: S123)", async () => {
  const { loaded } = await loadForm(reference("glue"), "glue", packages);
  assert.deepEqual(recordProblems(loaded.composed), []);
  assert.deepEqual(recordProblems({ ...loaded.composed, clock: "none" }).map((d) => d.code), ["T331"]);
  // and a record in which a view of the pad cannot play the pad's cutoff (a part-local Control is always its part's,
  // so no file of this task builds to this; the play's turn of each cutoff is the check a leg can fail)
  const views = { ...loaded.composed.viewControls, "pad.view.face": { depth: "depth", cutoff: null } };
  assert.deepEqual(recordProblems({ ...loaded.composed, viewControls: views }).map((d) => d.code), ["T325"]);
  assert.deepEqual(await codes("dialect", { text: swap('.clock("display")', '.clock("none")') }), ["S123", "T300"]);
});

test("the import rule reads a file's specifiers, whatever the form of the import", () => {
  assert.deepEqual(importProblems('import { compose } from "kit/compose";\nimport { voice } from "voice";\n', "glue"), []);
  assert.deepEqual(importProblems('import { workbench } from "workbench";\n', "dialect"), []);
  assert.deepEqual(importProblems('import { compose } from "kit/compose";\n', "dialect").map((d) => [d.code, d.line]), [["T303", 1]]);
  assert.deepEqual(importProblems('const x = 1;\nimport "./side.js";\nconst m = await import("node:fs");\n', "glue").map((d) => d.line), [2, 3]);
  assert.equal(TASK.name, "fm-trio");
});

test("the command: exit codes, the printed lines and the log", async () => {
  const dir = await leg("glue", { text: swap("value: 600", "value: 700") });
  const log = join(tmpdir(), `workbench-trial-log-${process.pid}.jsonl`);
  /** @type {string[]} */
  const said = [];
  const { log: out, error } = console;
  console.log = (...a) => { said.push(a.join(" ")); };
  console.error = (...a) => { said.push(a.join(" ")); };
  process.env.WORKBENCH_TRIAL_LOG = log;
  try {
    assert.equal(await main(["--form", "glue", dir]), EXIT.violations);
    assert.ok(said.some((l) => l.includes("workbench.js:0: T312 pad's cutoff") && l.includes("\n  fix: ")));
    assert.equal(await main([dir]), EXIT.usage);
    assert.equal(await main(["--form", "other", dir]), EXIT.usage);
    assert.equal(await main(["--form", "glue", join(dir, "nowhere")]), EXIT.target);
    assert.equal(await main(["--help"]), EXIT.ok);
    const lines = readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l));
    assert.deepEqual(lines.map((l) => l.ok), [false, false, false, false, true]);
    assert.deepEqual(lines[0].codes, ["T312"]);
    assert.equal(lines[0].form, "glue");
  } finally {
    console.log = out; console.error = error;
    delete process.env.WORKBENCH_TRIAL_LOG;
    rmSync(dir, { recursive: true, force: true });
    rmSync(log, { force: true });
  }
  await assert.rejects(checkLeg(join(tmpdir(), "workbench-trial-nowhere"), "glue"), CheckTargetError);
});

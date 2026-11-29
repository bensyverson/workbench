// SPIKE (leaf lE1NU0, 2026-11-29): part 1's evidence, run.   node scripts/workbench-dialect-spike/run.js
// Loads each ported workbench Program, compares the composed record with the one the original glue builds, plays it
// in the page host's session, then shows the diagnostics, the Argument address and the override. Not kept code.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../pkg/dir.js";
import { loadWorkbench } from "../../kit/page/host/load.js";
import { createSession } from "../../kit/page/host/session.js";
import { placedViews } from "../../kit/page/host/view-feed.js";
import { fakeContext, frames } from "../../kit/page/fixtures/bench.js";
import { siteOf } from "../../kit/define/index.js";
import { voicePackage } from "../../kit/page/host/test/voice-fixture.js";
import { loadWorkbenchProgram, print, ENV } from "./load.js";
import { mixerPackage } from "./ports/fm/mixer-package.js";

const root = (/** @type {string} */ p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
/** A port's Program files, by path. @param {string} port */
const filesOf = (port) => {
  const dir = here(`./ports/${port}`);
  /** @type {Record<string, string>} */
  const files = { "workbench.js": readFileSync(`${dir}/workbench.js`, "utf8") };
  for (const f of readdirSync(`${dir}/parts`)) files[`parts/${f}`] = readFileSync(`${dir}/parts/${f}`, "utf8");
  return files;
};
const errors = (/** @type {any[]} */ ds) => ds.filter((d) => d.severity === "error");
const section = (/** @type {string} */ t) => console.log(`\n=== ${t} ===`);
/** A composed record without the glue's own line numbers, which differ by construction. @param {any} c */
const comparable = (c) => JSON.parse(JSON.stringify(c, (k, v) => (k === "line" ? undefined : v)));
/** Plays a loaded workbench two display frames in the page host's session. @param {any} loaded */
const play = (loaded) => {
  const f = frames();
  const session = createSession(loaded, { context: fakeContext(), requestFrame: f.requestFrame, onCommit: () => {}, onStage: () => {} });
  session.start(); f.tick(0); f.tick(16);
  return session;
};

const VIEWS = { dots: readPackageDir(root("examples/views/dots")), badge: readPackageDir(root("examples/views/badge")) };
const CAMERA = { lensbench: readPackageDir(root("scripts/camera-trial/lens/lensbench")), camera: readPackageDir(root("scripts/camera-trial/fixtures/leg/camera")) };
const FM = { voice: await voicePackage(), mixer: await mixerPackage() };

/** @param {string} port @param {Record<string, any>} packages @param {string | null} gluePath */
async function ported(port, packages, gluePath) {
  section(`port: ${port}`);
  const files = filesOf(port);
  const w = await loadWorkbenchProgram({ packages, files });
  console.log(print(w.diagnostics) || "no diagnostics");
  assert.deepEqual(errors(w.diagnostics), []);
  for (const l of w.plan) console.log(`plan: ${l}`);
  if (gluePath) {
    const glue = await loadWorkbench({ packages, glue: { path: "workbench.js", text: readFileSync(root(gluePath), "utf8") } }, ENV);
    assert.deepEqual(errors(glue.diagnostics), []);
    const a = comparable(w.composed), b = comparable(glue.composed);
    // the lens part is named by its Program ("double-gauss") in both; nothing else may differ
    assert.deepEqual(a, b);
    console.log(`composed record: equal to the one ${gluePath} builds (line numbers aside)`);
  }
  const session = play(w.loaded);
  console.log(`played in kit/page/host's createSession: T = ${session.page.run.seconds} s, layout ${session.layout?.kind}, views ${placedViews(session.layout).map((/** @type {any} */ v) => `${v.part}.${v.view}`).join(", ")}`);
  const lines = Object.fromEntries(Object.entries(files).map(([p, t]) => [p, t.trimEnd().split("\n").length]));
  console.log(`files: ${JSON.stringify(lines)}`);
  return { w, session, files };
}

const views = await ported("views", VIEWS, "examples/views/workbench.js");
await ported("camera", CAMERA, "scripts/camera-trial/fixtures/leg/workbench.js");
const fm = await ported("fm", FM, null);
{
  const controls = fm.w.composed.parts.find((/** @type {any} */ p) => p.name === "page").controls;
  console.log(`the FM page's Controls: ${Object.keys(controls).join(", ")}`);
  const wires = fm.w.composed.wires.map((/** @type {any} */ w) => `${w.from} → ${w.to}`);
  console.log(`wires: ${wires.join("; ")}`);
}

section("diagnostics with spans: a workbench Program with one mistake each");
/** @param {string} label @param {(text: string) => string} edit @param {string[]} expect  the codes, in order */
async function mistake(label, edit, expect) {
  const files = { ...views.files, "workbench.js": edit(views.files["workbench.js"]) };
  assert.notEqual(files["workbench.js"], views.files["workbench.js"], `${label}: the edit changed nothing`);
  const w = await loadWorkbenchProgram({ packages: VIEWS, files });
  const errs = errors(w.diagnostics);
  console.log(`\n-- ${label}\n${print(errs)}`);
  assert.deepEqual(errs.map((d) => d.code), expect);
  for (const d of errs) console.log(`   line ${d.line} holds: ${files["workbench.js"].split("\n")[d.line - 1]?.trim()}`);
}
await mistake("a part the Program does not declare (the Grammar's own check, no package needed)", (t) => t.replace('"plot.out.poked"', '"plat.out.poked"'), ["G102"]);
await mistake("a port the part's package does not declare (kit/compose's S111, placed by elaborate.js)", (t) => t.replace('"plot.out.poked"', '"plot.out.pokes"'), ["S111"]);
await mistake("an Event output into a value input (kit/compose's S201)", (t) => t.replace('.wire("plot.out.poked", "note.in.n")', '.wire("page.out.poke", "note.in.n")'), ["S201"]);
// S112's message cites the other wire's line: the line of elaborate.js's call, since kit/compose reads sites from the stack
await mistake("an input wired twice (S112; the line inside its message is elaborate.js's, not the Program's)", (t) => t.replace('.wire("plot.out.poked", "note.in.n")', '.wire("plot.out.poked", "note.in.n")\n  .wire("plot.out.poked", "note.in.n")'), ["S112"]);
await mistake("a stack with no frame path (the .edge line removed): S251 at the .show line", (t) => t.replace(/\n  \.edge\([^\n]*\n/, "\n"), ["S251"]);
await mistake("a malformed option (the Grammar's shape: B004)", (t) => t.replace('"note.in.n")', '"note.in.n", { delay: "yes" })'), ["B004"]);
await mistake("a layout node used before it is declared (the slot check sees only the record so far)", (t) => t.replace('  .split("root", "row", [2, 1], ["main", "side"])\n', "").replace('  .stack("main"', '  .split("root", "row", [2, 1], ["main", "side"])\n  .stack("main"'), ["G104", "G104"]);
await mistake("no clock, beside a part that ticks (needs the package's runtime: elaborate.js)", (t) => t.replace('.clock("display")', '.clock("none")'), ["G201", "G201"]);

section("an Argument address on a split fraction, and an override of it");
{
  const address = "views-fixture.split#0:2[0]";
  const site = siteOf(views.w.record, `arg.${address}`);
  assert.ok(site);
  console.log(`siteOf(record, "arg.${address}") = line ${site.loc.start?.line ?? /** @type {any} */ (site.loc).line}, slot ${site.slot}, value ${JSON.stringify(site.value)}, min ${site.min}`);
  console.log(`the text there: ${views.files["workbench.js"].split("\n")[(site.loc.start?.line ?? /** @type {any} */ (site.loc).line) - 1].trim()}`);
  const over = await loadWorkbenchProgram({ packages: VIEWS, files: views.files }, { args: { [address]: 5 } });
  assert.deepEqual(errors(over.diagnostics), []);
  console.log(`built with { "${address}": 5 }: the layout's fractions are ${JSON.stringify(over.composed.layout.fractions)} (the text's: ${JSON.stringify(views.w.composed.layout.fractions)})`);
  assert.deepEqual(over.composed.layout.fractions, [5, 1]);
  const edited = await loadWorkbenchProgram({ packages: VIEWS, files: { ...views.files, "workbench.js": views.files["workbench.js"].replace("[2, 1]", "[5, 1]") } });
  assert.deepEqual(comparable(over.composed), comparable(edited.composed));
  console.log("the same record as the text edited to [5, 1]");
  const refused = await loadWorkbenchProgram({ packages: VIEWS, files: views.files }, { args: { [address]: -1 } });
  console.log(`built with { "${address}": -1 }:\n${print(errors(refused.diagnostics))}`);
  assert.deepEqual(errors(refused.diagnostics).map((d) => d.code), ["B004"]);
  const zero = await loadWorkbenchProgram({ packages: VIEWS, files: views.files }, { args: { [address]: 0 } });
  console.log(`built with { "${address}": 0 } (the slot's own check):\n${print(errors(zero.diagnostics))}`);
  assert.deepEqual(errors(zero.diagnostics).map((d) => d.code), ["G106"]);
  // the same for an edge's offset: a number no glue call gives an address today (kit/compose's .frame is a plain call)
  const edge = "views-fixture.edge#0:2.offset[0]";
  const moved = await loadWorkbenchProgram({ packages: VIEWS, files: views.files }, { args: { [edge]: 60 } });
  assert.deepEqual(errors(moved.diagnostics), []);
  console.log(`built with { "${edge}": 60 }: the edge is ${JSON.stringify(moved.composed.frames[0].edge)} (the text's: ${JSON.stringify(views.w.composed.frames[0].edge)})`);
  assert.deepEqual(moved.composed.frames[0].edge.offset, [60, 50]);
}
console.log("\nall assertions held");

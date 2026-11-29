// SPIKE (leaves lE1NU0 and wPQDbH, 2026-11-29): the one-file form's evidence, run.
//   node scripts/workbench-dialect-spike/run.js
// Loads each one-file workbench Program, compares the composed record with the one the original glue builds, plays it
// in the page host's session, then shows the diagnostics, the Argument addresses and the overrides. Not kept code.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../pkg/dir.js";
import { loadWorkbench } from "../../kit/page/host/load.js";
import { createSession } from "../../kit/page/host/session.js";
import { placedViews } from "../../kit/page/host/view-feed.js";
import { fakeContext, frames } from "../../kit/page/fixtures/bench.js";
import { siteOf } from "../../kit/define/index.js";
import { voicePackage } from "../../kit/page/host/test/voice-fixture.js";
import { stillPackages, stillGlue } from "../../kit/page/host/test/still-fixture.js";
import { loadWorkbenchProgram, print, ENV } from "./load.js";
import { mixerPackage } from "./ports/mixer-package.js";

const root = (/** @type {string} */ p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const errors = (/** @type {any[]} */ ds) => ds.filter((d) => d.severity === "error");
const section = (/** @type {string} */ t) => console.log(`\n=== ${t} ===`);
/** A composed record without its calls' line numbers, which differ by construction. @param {any} c */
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

/**
 * @param {string} port @param {Record<string, any>} packages
 * @param {{ path: string, rename?: [string, string] } | null} glue  today's glue to compare with; `rename` is a part's name the one-file form had to change (an identifier)
 */
async function ported(port, packages, glue) {
  section(`port: ${port}`);
  const text = readFileSync(here(`./ports/${port}.js`), "utf8");
  const w = await loadWorkbenchProgram({ packages, text });
  console.log(print(w.diagnostics) || "no diagnostics");
  assert.deepEqual(errors(w.diagnostics), []);
  for (const l of w.plan) console.log(`plan: ${l}`);
  if (glue) {
    let glueText = readFileSync(root(glue.path), "utf8");
    if (glue.rename) { assert.ok(glueText.includes(glue.rename[0])); glueText = glueText.replace(glue.rename[0], glue.rename[1]); }
    const built = await loadWorkbench({ packages, glue: { path: "workbench.js", text: glueText } }, ENV);
    assert.deepEqual(errors(built.diagnostics), []);
    assert.deepEqual(comparable(w.composed), comparable(built.composed));
    console.log(`composed record: equal to the one ${glue.path} builds (line numbers aside${glue.rename ? `; the glue's ${glue.rename[0]} read as ${glue.rename[1]}` : ""})`);
    console.log(`lines: ${text.trimEnd().split("\n").length} here, ${glueText.trimEnd().split("\n").length} in the glue`);
  }
  const session = play(w.loaded);
  console.log(`played in kit/page/host's createSession: T = ${session.page.run.seconds} s, layout ${session.layout?.kind}, views ${placedViews(session.layout).map((/** @type {any} */ v) => `${v.part}.${v.view}`).join(", ")}`);
  return { w, session, text };
}

const views = await ported("views", VIEWS, { path: "examples/views/workbench.js" });
await ported("camera", CAMERA, { path: "scripts/camera-trial/fixtures/leg/workbench.js", rename: ['lensbench("double-gauss")', 'lensbench("gauss")'] });
const fm = await ported("fm", FM, null);
{
  const controls = fm.w.composed.parts.find((/** @type {any} */ p) => p.name === "page").controls;
  console.log(`the FM page's Controls: ${Object.keys(controls).join(", ")}`);
  const wires = fm.w.composed.wires.map((/** @type {any} */ w) => `${w.from} → ${w.to}`);
  console.log(`wires: ${wires.join("; ")}`);
}

section("diagnostics with spans: the views Program with one mistake each");
/**
 * @param {string} label @param {(text: string) => string} edit @param {string[]} expect  the codes, in order
 * @param {RegExp} holds  what the line of each diagnostic must hold: the mistake itself
 */
async function mistake(label, edit, expect, holds) {
  const text = edit(views.text);
  assert.notEqual(text, views.text, `${label}: the edit changed nothing`);
  const w = await loadWorkbenchProgram({ packages: VIEWS, text });
  const errs = errors(w.diagnostics);
  console.log(`\n-- ${label}\n${print(errs)}`);
  assert.deepEqual(errs.map((d) => d.code), expect);
  for (const d of errs) {
    const held = text.split("\n")[d.line - 1]?.trim() ?? "";
    console.log(`   line ${d.line} holds: ${held}`);
    assert.match(held, holds, `${label}: line ${d.line} does not hold the mistake`);
    assert.doesNotMatch(`${d.message} ${d.fix ?? ""}`, /\.frame\(|compose\(|elaborate|key 'part'/, `${label}: the message does not speak the one-file surface`);
  }
  return { text, errs };
}
const WIRE = ".wire(plot.out.poked, note.in.n)";
await mistake("a part the workbench was never handed (the kit's ref(\"part\"): B003, at each use)", (t) => t.replace("    .part(note)\n", ""), ["B003", "B003", "B003"], /note\.(in|frame|view)\./);
await mistake("a part's name misspelled (JavaScript's own ReferenceError, placed at its line)", (t) => t.replace("plot.out.poked", "plat.out.poked"), ["G300"], /plat\.out\.poked/);
await mistake("two parts of one name (the kit's name(\"part\"): B002)", (t) => t.replace('badge("note")', 'badge("plot")'), ["B002"], /\.part\(note\)/);
await mistake("an address written as text, not a handle", (t) => t.replace("plot.out.poked", '"plot.out.poked"'), ["G101"], /"plot\.out\.poked"/);
await mistake("a port the part's package does not declare (kit/compose's S111)", (t) => t.replace("plot.out.poked", "plot.out.pokes"), ["S111"], /plot\.out\.pokes/);
await mistake("an Event output into a value input (kit/compose's S201)", (t) => t.replace(WIRE, ".wire(page.out.poke, note.in.n)"), ["S201"], /page\.out\.poke, note\.in\.n/);
{
  const twice = await mistake("an input wired twice (S112, which cites the other wire's line)", (t) => t.replace(WIRE, `${WIRE}\n    ${WIRE}`), ["S112"], /plot\.out\.poked, note\.in\.n/);
  const first = twice.text.split("\n").findIndex((l) => l.includes(WIRE)) + 1;
  assert.equal(twice.errs[0].line, first + 1);
  assert.match(twice.errs[0].message, new RegExp(`\\(line ${first}\\)`), "S112 cites a line of the workbench Program");
}
await mistake("a stack with no frame path (the .edge line removed): S251, at the .stack line", (t) => t.replace(/\n    \.edge\([^\n]*\n/, "\n"), ["S251"], /\.stack\("main"/);
await mistake("a view the part's package does not declare (S111, at the node that lists it)", (t) => t.replace("plot.view.table", "plot.view.tabel"), ["S111"], /plot\.view\.tabel/);
await mistake("the glue's verb for an edge", (t) => t.replace(".edge(", ".frame("), ["G107"], /\.frame\(note/);
await mistake("a malformed option (the Grammar's shape: B004)", (t) => t.replace("note.in.n)", 'note.in.n, { delay: "yes" })'), ["B004"], /delay: "yes"/);
await mistake("a layout node misspelled (the kit's ref(\"node\"): B003 and its did-you-mean)", (t) => t.replace('["main", "side"]', '["mian", "side"]'), ["B003"], /"mian"/).then(({ errs }) => assert.match(errs[0].message, /Did you mean 'main'/));
await mistake("no clock, beside a part that ticks (kit/compose's S123, one per part, at the .clock line)", (t) => t.replace('.clock("display")', '.clock("none")'), ["S123", "S123"], /\.clock\("none"\)/);
await mistake("the audio clock, designed and not built (kit/compose's S122)", (t) => t.replace('.clock("display")', '.clock("audio")'), ["S122"], /\.clock\("audio"\)/);
{
  // what the file-per-part form refused (G102, G104): a wire above its part, a split above its nodes. ref() resolves forward.
  const SPLIT = '    .split("root", "row", [2, 1], ["main", "side"])\n';
  const text = views.text.replace(SPLIT, "").replace("    .part(plot)\n", `${SPLIT}    .part(plot)\n`).replace("    .part(note)\n", "").replace("    .edge(", "    .part(note)\n    .edge(");
  assert.ok(text.indexOf(".split(") < text.indexOf(".stack(") && text.indexOf(WIRE) < text.indexOf(".part(note)"));
  const w = await loadWorkbenchProgram({ packages: VIEWS, text });
  assert.deepEqual(errors(w.diagnostics), []);
  assert.deepEqual(comparable(w.composed).layout, comparable(views.w.composed).layout);
  console.log("\n-- a split above its nodes and a wire above its part: no diagnostics, the same layout");
}

section("the declared clock reaches the composed record");
{
  // two packages with nothing to animate (the host tests' still fixture: both runtimes step on demand)
  const STILL = await stillPackages();
  const still = (/** @type {string} */ clock) => `import { workbench, page } from "workbench";
import { lens } from "lens";
import { camera } from "camera";
export default ($) => {
  const l = lens("l");
  const c = camera("c");
  return workbench("still")${clock}
    .part(l)
    .part(c)
    .wire(page.out.focal, l.in.focal)
    .wire(l.out.focal, c.in.focal)
    .split("root", "row", [1, 1], [l.view.bench, c.view.finder])
    .show("root");
};
`;
  for (const [call, expect] of [['\n    .clock("none")', "none"], ['\n    .clock("display")', "display"], ["", "display"]]) {
    const w = await loadWorkbenchProgram({ packages: STILL, text: still(call) });
    assert.deepEqual(errors(w.diagnostics), []);
    assert.equal(w.composed.clock, expect);
    const glue = await loadWorkbench({ packages: STILL, glue: { path: "workbench.js", text: stillGlue(call.trim()) } }, ENV);
    assert.deepEqual(comparable(w.composed), comparable(glue.composed));
    console.log(`${call.trim() || "no .clock call"}: the composed record's clock is "${w.composed.clock}", and the record equals the glue's`);
  }
  assert.equal(views.w.composed.clock, "display");
}

section("an Argument address on a split fraction, and an override of it");
{
  const address = "views-fixture.split#0:2[0]";
  const site = siteOf(views.w.record, `arg.${address}`);
  assert.ok(site);
  const at = site.loc.start?.line ?? /** @type {any} */ (site.loc).line;
  console.log(`siteOf(record, "arg.${address}") = line ${at}, slot ${site.slot}, value ${JSON.stringify(site.value)}, min ${site.min}`);
  console.log(`the text there: ${views.text.split("\n")[at - 1].trim()}`);
  assert.match(views.text.split("\n")[at - 1], /\.split\("root", "row", \[2, 1\]/);
  const over = await loadWorkbenchProgram({ packages: VIEWS, text: views.text }, { args: { [address]: 5 } });
  assert.deepEqual(errors(over.diagnostics), []);
  console.log(`built with { "${address}": 5 }: the layout's fractions are ${JSON.stringify(over.composed.layout.fractions)} (the text's: ${JSON.stringify(views.w.composed.layout.fractions)})`);
  assert.deepEqual(over.composed.layout.fractions, [5, 1]);
  const edited = await loadWorkbenchProgram({ packages: VIEWS, text: views.text.replace("[2, 1]", "[5, 1]") });
  assert.deepEqual(comparable(over.composed), comparable(edited.composed));
  console.log("the same record as the text edited to [5, 1]");
  const refused = await loadWorkbenchProgram({ packages: VIEWS, text: views.text }, { args: { [address]: -1 } });
  console.log(`built with { "${address}": -1 }:\n${print(errors(refused.diagnostics))}`);
  assert.deepEqual(errors(refused.diagnostics).map((d) => d.code), ["B004"]);
  const zero = await loadWorkbenchProgram({ packages: VIEWS, text: views.text }, { args: { [address]: 0 } });
  console.log(`built with { "${address}": 0 } (the slot's own check):\n${print(errors(zero.diagnostics))}`);
  assert.deepEqual(errors(zero.diagnostics).map((d) => d.code), ["G106"]);
  // the same for an edge's offset: a number no glue call gives an address today (kit/compose's .frame is a plain call)
  const edge = "views-fixture.edge#0:2.offset[0]";
  const moved = await loadWorkbenchProgram({ packages: VIEWS, text: views.text }, { args: { [edge]: 60 } });
  assert.deepEqual(errors(moved.diagnostics), []);
  console.log(`built with { "${edge}": 60 }: the edge is ${JSON.stringify(moved.composed.frames[0].edge)} (the text's: ${JSON.stringify(views.w.composed.frames[0].edge)})`);
  assert.deepEqual(moved.composed.frames[0].edge.offset, [60, 50]);
  // and a part's own argument, in the same file by the same mechanism: the first dot's radius
  const dot = "plot.dot#0:0.r";
  const grown = await loadWorkbenchProgram({ packages: VIEWS, text: views.text }, { args: { [dot]: 9 } });
  assert.deepEqual(errors(grown.diagnostics), []);
  const typed = await loadWorkbenchProgram({ packages: VIEWS, text: views.text.replace("r: 6", "r: 9") });
  assert.deepEqual(comparable(grown.composed), comparable(typed.composed));
  assert.notDeepEqual(comparable(grown.composed), comparable(views.w.composed));
  console.log(`built with { "${dot}": 9 }: the same record as the text edited to r: 9`);
}
console.log("\nall assertions held");

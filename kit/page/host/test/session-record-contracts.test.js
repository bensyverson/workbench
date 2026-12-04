// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// Two decisions the host used to make for itself are data in the composed record, and the host reads them there (the
// workbench-as-a-Dialect spike, Rulings 1): which Controls a view may play (`viewControls`) and what moves the run's
// time (`clock`). Serve-beyond cases: an FM synth of two voices of one package (voice-fixture.js), each face reaching
// its own voice's knobs, and a timeless lens-plus-camera glue that declares clock none (still-fixture.js).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset, reloadText } from "../../../core/load.js";
import { RENDER_FIXTURE } from "../fixtures/render-fixture.js";
import { createSession } from "../session.js";
import { createElementEvents } from "../element-events.js";
import { frames } from "../../fixtures/bench.js";
import { voicePackage, duoGlue } from "./voice-fixture.js";
import { stillPackages, stillGlue } from "./still-fixture.js";
import { renderDiagnostics } from "../view-check.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const load = (packages, glueText) => loadWorkbench({ packages, glue: { path: "workbench.js", text: glueText } }, env);
function start(loaded) {
  const f = frames();
  const s = createSession(loaded, { requestFrame: f.requestFrame });
  s.start(); f.tick(0); f.tick(16);
  return { session: s, f, run: s.page.run };
}
const errors = (loaded) => loaded.diagnostics.filter((d) => d.severity === "error");

// ---- which Controls a view may play ----

test("two voices of one package: the loaded record lists each face's Controls, its own voice's and the shared one wired to it", async () => {
  const loaded = await load({ voice: await voicePackage() }, duoGlue());
  assert.deepEqual(errors(loaded), []);
  assert.deepEqual(loaded.composed.viewControls, {
    "a.view.face": { depth: "depth", tag: null, cutoff: "a.cutoff" },
    "b.view.face": { depth: null, tag: null, cutoff: "b.cutoff" },
  });
});

test("the session reads the record's table and derives nothing: a record that says b's face plays depth is believed, wires or no", async () => {
  const loaded = await load({ voice: await voicePackage() }, duoGlue());
  const table = { ...loaded.composed.viewControls, "b.view.face": { ...loaded.composed.viewControls["b.view.face"], depth: "depth" }, "a.view.face": { tag: null, cutoff: "a.cutoff" } };
  const b = start({ ...loaded, composed: { ...loaded.composed, viewControls: table } });
  assert.deepEqual(b.session.viewEvent("b", "wb-control", { control: "depth", value: { value: 7 } }), [], "the record says b's face plays it");
  const no = b.session.viewEvent("a", "wb-control", { control: "depth", value: { value: 3 } });
  assert.deepEqual(no.map((d) => d.code), ["N013"], "the record says a's face does not, though a wire carries depth to a");
  assert.match(no[0].message, /does not declare/);
  assert.match(no[0].message, /tag, cutoff/);
});

test("a view's wb-control may name its view: the table is by view, and a view the part lacks reaches nothing", async () => {
  const loaded = await load({ voice: await voicePackage() }, duoGlue());
  const b = start(loaded);
  assert.deepEqual(b.session.viewEvent("a", "wb-control", { control: "depth", value: { value: 3 } }, "face"), []);
  const no = b.session.viewEvent("a", "wb-control", { control: "depth", value: { value: 3 } }, "scope");
  assert.deepEqual(no.map((d) => d.code), ["N013"]);
  assert.match(no[0].message, /a\.view\.scope/);
});

/** Element events over a reach table alone: every other seam throws if it is asked. */
function events(table, controls = ["depth", "a.cutoff"]) {
  const logged = [];
  const never = (what) => () => { throw new Error(`${what} was asked`); };
  const e = createElementEvents({
    controls: () => controls.map((name) => ({ name })),
    reach: (part, view) => table[`${part}.view.${view ?? "face"}`] ?? null,
    control: (name, record) => { logged.push([name, record]); return []; },
    setParam: never("setParam"), writeProblem: never("writeProblem"), declares: never("declares"), build: never("build"), logRebuild: never("logRebuild"), commit: never("commit"), refused: never("refused"),
  });
  return { e, logged };
}

test("element events: a view's Control is looked up in its reach, by the name its part's UI declares, and sent by its page name", () => {
  const { e, logged } = events({ "a.view.face": { depth: "depth", cutoff: "a.cutoff", tag: null } });
  assert.deepEqual(e.handle("wb-control", { control: "depth", value: { value: 1 } }, "a"), []);
  assert.deepEqual(e.handle("wb-control", { control: "cutoff", value: { value: 2 } }, "a"), []);
  assert.deepEqual(logged, [["depth", { value: 1 }], ["a.cutoff", { value: 2 }]]);
});

test("element events: N013 is for a name not declared, or a part with no view", () => {
  const { e, logged } = events({ "a.view.face": { depth: "depth", tag: null } });
  const undeclared = e.handle("wb-control", { control: "volume", value: { value: 1 } }, "a");
  assert.deepEqual(undeclared.map((d) => d.code), ["N013"]);
  assert.match(undeclared[0].message, /does not declare/);
  assert.match(undeclared[0].message, /depth, tag/);
  const noView = e.handle("wb-control", { control: "depth", value: { value: 1 } }, "z");
  assert.deepEqual(noView.map((d) => d.code), ["N013"]);
  assert.match(noView[0].message, /part z/);
  assert.match(noView[0].message, /none/);
  for (const control of ["__proto__", "constructor", "toString", "b.depth", 5, null, undefined]) assert.deepEqual(e.handle("wb-control", { control, value: {} }, "a").map((d) => d.code), ["N013"], String(control));
  assert.deepEqual(logged, []);
});

test("element events: a send to a Control the part declares and the workbench file took away is dropped: no refusal, nothing logged, whatever it carries", () => {
  const { e, logged } = events({ "a.view.face": { tag: null } });
  for (const detail of [{ control: "tag", value: { value: "x" } }, { control: "tag", value: 7 }, { control: "tag", value: { value: "x" }, phase: "preview" }]) {
    assert.deepEqual(e.handle("wb-control", detail, "a"), [], JSON.stringify(detail));
    assert.deepEqual(e.judge("wb-control", detail, "a"), [], JSON.stringify(detail));
  }
  assert.deepEqual(logged, []);
});

// ---- what moves the run's time ----

test("the Lens-plus-camera glue declares clock none: it loads clean, and the record and the run carry it", async () => {
  const loaded = await load(await stillPackages(), stillGlue());
  assert.deepEqual(errors(loaded), []);
  assert.equal(loaded.composed.clock, "none");
  const b = start(loaded);
  assert.equal(b.run.clock, "none");
  assert.equal(b.session.page.status().clock, "none");
});

test("clock none: the host's display frames move nothing; a view's knob steps both parts at once, and only then", async () => {
  const b = start(await load(await stillPackages(), stillGlue()));
  for (const ms of [32, 48, 1000, 9000]) b.f.tick(ms);
  assert.equal(b.run.seconds, 0, "frames passed and T stands");
  assert.deepEqual(b.run.log.inputs, []);
  assert.deepEqual([b.run.state("l").steps, b.run.state("c").steps], [1, 1], "the instant at 0, and no other");
  assert.deepEqual(b.session.viewEvent("l", "wb-control", { control: "focal", value: { value: 85 } }), []);
  assert.deepEqual([b.run.state("l").focal, b.run.state("c").focal], [85, 85], "in force before the next frame, lens then camera");
  assert.deepEqual(b.run.log.inputs.map((e) => e.kind), ["control"]);
  b.f.tick(9016); b.f.tick(20000);
  assert.deepEqual([b.run.state("l").steps, b.run.state("c").steps], [2, 2]);
  assert.deepEqual(b.run.log.inputs.map((e) => e.kind), ["control"], "and still no frame in the log");
});

test("the same glue with no .clock call runs on display frames, as every glue did: T moves and frames are logged", async () => {
  const loaded = await load(await stillPackages(), stillGlue(""));
  assert.deepEqual(errors(loaded), []);
  assert.equal(loaded.composed.clock, "display");
  const b = start(loaded);
  for (const ms of [32, 48, 64]) b.f.tick(ms);
  assert.ok(b.run.seconds > 0);
  assert.ok(b.run.log.inputs.some((e) => e.kind === "frame"));
});

test("a new text that changes the glue's clock is a new run, not an edit put in force: install asks for a reload", async () => {
  const packages = await stillPackages();
  const b = start(await load(packages, stillGlue()));
  const same = b.session.install(await load(packages, stillGlue()));
  assert.equal(same.reload, undefined, "the same clock installs in place");
  const other = b.session.install(await load(packages, stillGlue('.clock("display")')));
  assert.deepEqual([other.ok, other.reload], [false, true]);
  assert.equal(b.run.clock, "none", "the run in force keeps the clock it was made with");
});

test("clock none beside a lens that ticks is refused when the workbench loads: S123, at the glue's .clock line", async () => {
  const loaded = await load(await stillPackages("{ tick: 1 / 30 }"), stillGlue());
  const ds = errors(loaded);
  assert.deepEqual(ds.map((d) => d.code), ["S123"]);
  assert.match(ds[0].message, /part 'l' \(lens\)/);
  assert.equal(ds[0].line, 10, "the .clock call");
  assert.match(ds[0].fix, /\.clock\("display"\)/);
  assert.equal(loaded.composed, null);
});

// ---- a package played alone: the clock comes from its runtime (there is no .clock call to read) ----

const unchecked = { ...env, renderCheck: async () => [] };
const examplePackage = (path) => readPackageDir(fileURLToPath(new URL(`../../../../${path}`, import.meta.url)));

test("a package's example played alone, whose runtime is demand-only, plays as clock none: no timeline, a start checkpoint only", async () => {
  const loaded = await loadPreset({ packages: { grotesk: examplePackage("examples/gallery/grotesk/grotesk") }, package: "grotesk", example: "examples/light.js" }, unchecked);
  assert.deepEqual(errors(loaded), []);
  assert.equal(loaded.composed.clock, "none");
  const b = start(loaded);
  assert.equal(b.run.clock, "none");
  assert.equal(b.session.page.status().clock, "none");
  assert.equal(b.run.timeline, false);
  assert.equal(b.run.checkpoints.length, 1);
  assert.equal(b.session.snapshot().timeline, false, "so the host shows no scrubber");
});

test("a package's example whose runtime ticks keeps the display clock", async () => {
  const loaded = await loadPreset({ packages: { lens: examplePackage("examples/lens") }, package: "lens", example: "examples/bench.js" }, unchecked);
  assert.deepEqual(errors(loaded), []);
  assert.equal(loaded.composed.clock, "display");
});

// ---- what a new text may change and still be put in force on the run (issue 43varg) ----

const renderDir = (p) => fileURLToPath(new URL(`../../../../${RENDER_FIXTURE.dir}/${p}`, import.meta.url));
const RENDER_GLUE = readFileSync(renderDir(RENDER_FIXTURE.glue), "utf8");
const renderPackages = () => Object.fromEntries(RENDER_FIXTURE.packages.map((n) => [n, readPackageDir(renderDir(n))]));
const stackOf = (layout) => (layout.kind === "stack" ? layout : (layout.items ?? []).map(stackOf).find(Boolean) ?? null);
/** Where the plate is placed over the board, by the records and edges in force. */
const plateLeft = (session) => { const p = session.stack(stackOf(session.layout)); assert.ok(p.ok, p.message); return p.items[1].left; };
/** The render fixture running, and `edit` of its glue built on the same packages, as the editor's Apply builds it. */
async function edited(edit) {
  const loaded = await load(renderPackages(), RENDER_GLUE);
  assert.deepEqual(errors(loaded).map((d) => `${d.code} ${d.message}`), []);
  const b = start(loaded);
  const text = edit(RENDER_GLUE);
  assert.notEqual(text, RENDER_GLUE, "the edit changed the text");
  const next = await reloadText(loaded, text, env);
  assert.deepEqual(errors(next).map((d) => `${d.code} ${d.message}`), [], "the edited text builds");
  return { ...b, loaded, next, text };
}

test("a new text that changes only a glue frame edge is a new run: install asks for a reload, and never says ok while the run keeps the old edge", async () => {
  const b = await edited((t) => t.replace("offset: [195, 62]", "offset: [100, 62]"));
  const before = plateLeft(b.session);
  const r = b.session.install(b.next);
  assert.deepEqual([r.ok, r.reload], [false, true], "the run cannot take a new edge: the composed record's frames are not a part's record");
  assert.match(r.why, /frame/);
  assert.equal(plateLeft(b.session), before, "the run in force is untouched");
  assert.equal(b.session.texts.board, RENDER_GLUE, "and so is its text");
  // the new run places the plate by the new edge
  const fresh = start(await load(renderPackages(), b.text));
  assert.notEqual(plateLeft(fresh.session), before);
});

test("a new text that changes only a wire's options is a new run: install asks for a reload", async () => {
  const b = await edited((t) => t.replace(".wire(board.out.gain, plate.in.n)", ".wire(board.out.gain, plate.in.n, { delay: true })"));
  assert.equal(b.next.composed.wires.find((w) => w.to === "plate.in.n").delay, true);
  const r = b.session.install(b.next);
  assert.deepEqual([r.ok, r.reload], [false, true]);
  assert.match(r.why, /wire/);
  assert.equal(b.run.composed.wires.find((w) => w.to === "plate.in.n").delay, false, "the run in force keeps its wire");
});

test("what must still install in place: an edit of a part's own record, and one that only moves the glue's lines", async () => {
  // an argument of a part: its record changes, and what the run plans from records (a wire's conversions, an edge's numbers) is the run's to plan again
  const arg = await edited((t) => t.replace(".pin({ at: [40, 30] })", ".pin({ at: [44, 30] })"));
  assert.deepEqual(arg.session.install(arg.next), { ok: true });
  assert.deepEqual(arg.run.state("board").pins[0].x, 44);
  assert.equal(arg.session.texts.board, arg.text);
  // a comment above the .frame call moves its line, which the composed record keeps for diagnostics
  const moved = await edited((t) => t.replace("    .edge(", "    // the plate, mirrored\n    .edge("));
  assert.notDeepEqual(moved.next.composed.frames.map((f) => f.line), moved.loaded.composed.frames.map((f) => f.line), "the edit moved the edge's line");
  assert.deepEqual(moved.session.install(moved.next), { ok: true });
  // a param's declared value
  const tilt = await edited((t) => t.replace(`.param("tilt", { value: 0, min: -40, max: 40 })`, `.param("tilt", { value: 5, min: -40, max: 40 })`));
  assert.deepEqual(tilt.session.install(tilt.next), { ok: true });
  assert.equal(tilt.run.params("board").tilt, 5);
});

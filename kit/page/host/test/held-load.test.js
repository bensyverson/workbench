// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// The page loads files of several Programs: a package example whose Program holds others (built through kit/define's
// run), and a composing file whose parts hold parts and wire port families. A held Program's diagnostics are at their
// own lines, a warning stops nothing, a held Program nothing composes is not stepped, and a page edit of a literal in
// a held Program's call writes that call.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, loadWorkbench, reloadText } from "../../../core/load.js";
import { createSession } from "../session.js";
import { createEditor, rebuildWith } from "../../../core/editor.js";
import { frames } from "../../fixtures/bench.js";
import { hashText } from "../../../package/index.js";
import { env, errors, mount, play } from "./examples-fixture.js";
import { routerPackage, layoutPackage, routerWorkbench, layoutWorkbench, ROUTER_EXAMPLE, LAYOUT_EXAMPLE, ROUTER_GLUE, LAYOUT_GLUE } from "./holders-fixture.js";
import { textFileOf } from "../../../core/text-file.js";

/** The line (from 1) of the first line of `text` that holds `part`. */
const lineOf = (text, part) => {
  const n = text.split("\n").findIndex((l) => l.includes(part));
  assert.ok(n >= 0, `${part} is in the text`);
  return n + 1;
};
/** A text with one place changed. */
const edit = (text, from, to) => {
  assert.ok(text.includes(from), `${from} is in the text`);
  return text.replace(from, to);
};
const found = (w) => w.diagnostics.map((d) => [d.code, d.severity, d.line]);

const routerAlone = async (example) => loadPreset({ packages: { router: await routerPackage(example) }, package: "router", example: "examples/two.js" }, env);
const layoutAlone = async (example) => loadPreset({ packages: { layout: await layoutPackage(example) }, package: "layout", example: "examples/page.js" }, env);
const band = async (text = ROUTER_GLUE) => loadWorkbench({ packages: await routerWorkbench(), glue: { path: "workbench.js", text } }, env);
const book = async (text = LAYOUT_GLUE) => loadWorkbench({ packages: await layoutWorkbench(), glue: { path: "workbench.js", text } }, env);

// ---- one file whose Program holds others ----

test("a router that holds a bell and a drum loads alone and runs; the held Programs are not parts", async () => {
  const w = await routerAlone();
  assert.deepEqual(errors(w), []);
  assert.deepEqual(w.composed.parts.map((p) => p.name), ["desk"]);
  // nothing receives what a Program played alone sends: each member is an uncovered one, said and not an error
  // said at the Program's opening: the one file has no line of its own for a wire
  const opening = lineOf(ROUTER_EXAMPLE, 'return router("desk")');
  assert.deepEqual(found(w), [["S126", "warning", opening], ["S126", "warning", opening]]);
  const { s, f } = mount(w);
  s.start();
  play(f, 1000);
  assert.ok(s.page.run.state("desk").ticks > 3);
  assert.deepEqual(s.page.run.diagnostics.filter((d) => d.severity === "error"), []);
  assert.throws(() => s.page.run.state("low"), "a held Program is not stepped: the run has no such part");
});

test("a layout that holds two typefaces loads alone and runs", async () => {
  const w = await layoutAlone();
  assert.deepEqual(w.diagnostics, []);
  assert.deepEqual(w.composed.parts.map((p) => p.name), ["sheet"]);
  const { s, f } = mount(w);
  s.start();
  play(f, 500);
  assert.equal(s.page.run.state("sheet").height, 8, "each face's height is the input's default: nothing is composed");
});

test("a held Program's error is at its own line, and the holder is not built", async () => {
  const text = edit(ROUTER_EXAMPLE, ".size(3)", ".size(99)");
  const w = await routerAlone(text);
  assert.equal(w.composed, null);
  const refused = w.diagnostics.filter((d) => d.severity === "error");
  assert.deepEqual(refused.map((d) => [d.code, d.line]), [["B004", lineOf(text, ".size(99)")]]);
  assert.match(refused[0].text, /fix: /, "the builder's tip is listed with it");
});

test("a held Program's warning is at its own line, and the holder still runs", async () => {
  const text = edit(ROUTER_EXAMPLE, ".size(3)", ".size(7)");
  const w = await routerAlone(text);
  assert.deepEqual(errors(w), []);
  assert.deepEqual(found(w).filter(([c]) => c === "Q101"), [["Q101", "warning", lineOf(text, 'bell("low")')]]);
  assert.ok(w.composed);
});

test("a file that throws as it runs (a misspelled part) is H005 at the line that threw", async () => {
  const text = edit(ROUTER_EXAMPLE, ".instrument(feet)", ".instrument(fete)");
  const w = await routerAlone(text);
  assert.equal(w.composed, null);
  assert.deepEqual(found(w), [["H005", "error", lineOf(text, ".instrument(fete)")]]);
});

test("a Program opened and never handed over is refused at its own line", async () => {
  const text = edit(LAYOUT_EXAMPLE, 'export default () => layout("sheet")', 'export default () => (face("spare"), layout("sheet"))');
  const w = await layoutAlone(text);
  assert.equal(w.composed, null);
  assert.deepEqual(found(w), [["B020", "error", lineOf(text, 'face("spare")')]]);
});

/** The router's package with a library module, `parts.js`, whose function the example makes its low bell with. */
async function withParts(parts) {
  const example = edit(edit(ROUTER_EXAMPLE, 'const low = bell("low")\n    .size(3);', "const low = lowBell();"), "import { drum }", 'import { lowBell } from "../parts.js";\nimport { drum }');
  const files = await routerPackage(example);
  const manifest = JSON.parse(files["wb-package.json"]);
  manifest.files["parts.js"] = await hashText(parts);
  manifest.lib = [...manifest.lib, "parts.js"];
  return loadPreset({ packages: { router: { ...files, "parts.js": parts, "wb-package.json": JSON.stringify(manifest) } }, package: "router", example: "examples/two.js" }, env);
}

test("a diagnostic made in a package module names that module, not the example, beside its line", async () => {
  for (const [code, body] of [["H005", "missing"], ["B004", 'bell("low").size(0)']]) {
    const parts = `import { bell } from "./bell.grammar.js";\n\n\nexport const lowBell = () => ${body};\n`;
    const w = await withParts(parts);
    assert.deepEqual(w.diagnostics.map((d) => [d.code, d.file, d.line]), [[code, "parts.js", 4]]);
  }
});

// ---- a page edit of a literal in a held Program's call ----

/** The router played alone, with the editor a page has: commits and views' edits write into the text. */
async function desk(example = ROUTER_EXAMPLE) {
  const loaded = await routerAlone(example);
  assert.deepEqual(errors(loaded), []);
  const f = frames();
  const said = [], staged = [], remounts = [], writes = [];
  const current = { loaded, session: null };
  let editor = null;
  current.session = createSession(loaded, {
    requestFrame: f.requestFrame,
    onStage: (ds) => staged.push(...ds),
    onCommit: (c) => writes.push(editor.write(c).then((r) => { if (!r.ok) said.push(...r.diagnostics); })),
  });
  editor = createEditor({
    text: loaded.source,
    textFile: textFileOf(loaded),
    recordOf: (part) => current.session.recordOf(part),
    inForce: () => current.session.textInForce(),
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: (next, why) => { remounts.push(why); current.loaded = next; } }),
  });
  current.session.start(); f.tick(0); f.tick(16);
  const settle = async () => { await Promise.all(writes); };
  return { s: current.session, f, editor, said, staged, remounts, settle };
}

test("a view's wb-edit of a literal in a held Program's call writes that call, with the Program's name or without", async () => {
  for (const to of ["arg.low/low.size:0", "arg.low.size:0"]) {
    const d = await desk();
    assert.deepEqual(d.s.viewEvent("desk", "wb-edit", { to, value: 6, phase: "commit" }), [], to);
    await d.settle();
    assert.deepEqual(d.said, [], to);
    assert.equal(d.editor.text, edit(ROUTER_EXAMPLE, ".size(3)", ".size(6)"), to);
    assert.deepEqual(d.remounts, [], to);
    // and the next edit is of the record the new text built
    d.s.viewEvent("desk", "wb-edit", { to, value: 2, phase: "commit" });
    await d.settle();
    assert.equal(d.editor.text, edit(ROUTER_EXAMPLE, ".size(3)", ".size(2)"), to);
  }
});

test("the holder's own literal is written as before, beside a held one", async () => {
  const d = await desk();
  d.s.viewEvent("desk", "wb-edit", { to: "arg.desk.rate:0", value: 6, phase: "commit" });
  await d.settle();
  assert.equal(d.editor.text, edit(ROUTER_EXAMPLE, ".rate(4)", ".rate(6)"));
});

test("the holder's Controls into held calls preview and commit, and are written into the text", async () => {
  const d = await desk();
  assert.deepEqual(d.s.forms().map((c) => [c.name, c.disabled ?? false]), [["desk.size", false], ["desk.tune", false]]);
  assert.deepEqual(d.s.control("desk.size", { value: 5 }, { phase: "preview" }), []);
  d.f.tick(32);
  assert.deepEqual(d.s.control("desk.size", { value: 5 }), []);
  await d.settle();
  assert.deepEqual(d.s.control("desk.tune", { value: 8 }), []);
  await d.settle();
  assert.deepEqual([...d.said, ...d.staged], []);
  assert.equal(d.editor.text, edit(edit(ROUTER_EXAMPLE, ".size(3)", ".size(5)"), ".tune(2)", ".tune(8)"));
});

test("the holder's Grip on a held call is dragged and its release written into the text", async () => {
  const d = await desk();
  assert.deepEqual(d.s.page.grips().map((g) => [g.grip, g.disabled ?? false]), [["stretch", false]]);
  assert.deepEqual(d.s.viewEvent("desk", "wb-grip", { grip: "stretch", at: [3, 0], phase: "preview" }), []);
  assert.deepEqual(d.s.viewEvent("desk", "wb-grip", { grip: "stretch", at: [5, 0], phase: "commit" }), []);
  await d.settle();
  assert.deepEqual([...d.said, ...d.staged], []);
  assert.equal(d.editor.text, edit(ROUTER_EXAMPLE, ".size(3)", ".size(5)"));
});

test("a value the held Program refuses is not kept, and a computed argument there is not written", async () => {
  const d = await desk();
  const refused = d.s.viewEvent("desk", "wb-edit", { to: "arg.low.size:0", value: 99, phase: "commit" });
  assert.deepEqual(refused.map((x) => x.code), ["H012"]);
  await d.settle();
  assert.equal(d.editor.text, ROUTER_EXAMPLE);
  const computed = await desk(edit(ROUTER_EXAMPLE, ".size(3)", ".size(1 + 2)"));
  const no = computed.s.viewEvent("desk", "wb-edit", { to: "arg.low.size:0", value: 6, phase: "commit" });
  assert.deepEqual(no.map((x) => x.code), ["H011"]);
  assert.match(no[0].message, /1 \+ 2/);
});

// ---- a composing file whose parts hold parts and wire families ----

test("a router and the instruments it holds compose: an uncovered member is a warning, and the run delivers", async () => {
  const w = await band();
  assert.deepEqual(errors(w), []);
  assert.deepEqual(found(w), [["S126", "warning", lineOf(ROUTER_GLUE, ".part(desk)")]]);
  assert.match(w.diagnostics[0].message, /desk\.out\.send\.feet\.hit/);
  assert.deepEqual(w.composed.wires.map((x) => [x.from, x.to]), [["desk.out.send.low.ring", "low.in.ring"], ["desk.out.send.high.ring", "high.in.ring"]]);
  const { s, f } = mount(w);
  s.start();
  play(f, 600);
  assert.ok(s.page.run.state("low").hits > 0 && s.page.run.state("high").hits > 0);
  assert.equal(s.page.run.state("low").last, 60);
  assert.equal(s.page.run.state("feet").hits, 0, "nothing wires the drum's member");
  assert.deepEqual(s.page.run.diagnostics.filter((d) => d.severity === "error"), []);
});

test(".wireEach covers every member of the composing file's family", async () => {
  const w = await band(edit(edit(ROUTER_GLUE, "\n    .wire(desk.out.send.high.ring, high.in.ring)", ""), ".wire(desk.out.send.low.ring, low.in.ring)", ".wireEach(desk.out.send)"));
  assert.deepEqual(w.diagnostics, []);
  assert.deepEqual(w.composed.wires.map((x) => x.to), ["low.in.ring", "high.in.ring", "feet.in.hit"]);
});

test("a layout and its typefaces wired member by member compose and run", async () => {
  const w = await book();
  assert.deepEqual(w.diagnostics, []);
  assert.deepEqual(w.composed.wires.map((x) => x.to), ["sheet.in.height.serif", "sheet.in.height.sans", "sheet.in.glyphs.serif"]);
  const { s, f } = mount(w);
  s.start();
  play(f, 600);
  assert.equal(s.page.run.state("sheet").height, 11);
  assert.ok(s.page.run.state("sheet").set > 0);
});

test("a held part's error in a composing file is at its own line, once", async () => {
  const text = edit(ROUTER_GLUE, ".size(3)", ".size(99)");
  const w = await band(text);
  assert.equal(w.composed, null);
  assert.deepEqual(found(w).filter(([, s]) => s === "error"), [["B004", "error", lineOf(text, ".size(99)")]]);
});

test("a Program a part holds and nothing composes shows its warning at its own line, and is not a part", async () => {
  const text = edit(ROUTER_GLUE, '.route("three", feet.in.hit);', '.route("three", feet.in.hit)\n    .instrument(bell("spare").size(7));');
  const w = await band(text);
  assert.deepEqual(errors(w), []);
  assert.deepEqual(found(w).filter(([c]) => c === "Q101"), [["Q101", "warning", lineOf(text, 'bell("spare")')]]);
  assert.deepEqual(w.composed.parts.map((p) => p.name), ["desk", "low", "high", "feet"]);
});

test("a page edit of a literal in a held part's call writes that call of the composing file", async () => {
  const w = await band();
  const f = frames();
  const writes = [], current = { loaded: w, session: null };
  let editor = null;
  current.session = createSession(w, { requestFrame: f.requestFrame, onCommit: (c) => writes.push(editor.write(c)) });
  editor = createEditor({
    text: w.source,
    textFile: textFileOf(w),
    recordOf: (part) => current.session.recordOf(part),
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: (next) => { current.loaded = next; } }),
  });
  current.session.start(); f.tick(0); f.tick(16);
  assert.deepEqual(current.session.viewEvent("low", "wb-edit", { to: "arg.low.size:0", value: 5, phase: "commit" }), []);
  assert.deepEqual((await Promise.all(writes)).map((r) => r.ok), [true]);
  assert.equal(editor.text, edit(ROUTER_GLUE, ".size(3)", ".size(5)"));
});

test("a text built again keeps its warnings and runs", async () => {
  const w = await band();
  const again = await reloadText(w, edit(ROUTER_GLUE, ".size(4)", ".size(2)"), env);
  assert.deepEqual(errors(again), []);
  assert.deepEqual(again.diagnostics.map((d) => d.code), ["S126"]);
  const alone = await routerAlone();
  const next = await reloadText(alone, edit(ROUTER_EXAMPLE, ".size(3)", ".size(7)"), env);
  assert.deepEqual(errors(next), []);
  assert.ok(next.composed);
  assert.ok(next.diagnostics.some((d) => d.code === "Q101"));
});

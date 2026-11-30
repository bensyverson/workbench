// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// On the page, an edit to a call made in a package's module, not in the Program's own text, is refused with the file's
// name and writes nothing (issue EtATgS): from a preset that calls a library module's function, and from a composing
// file whose part comes from a package's exported function. The router and its instruments (holders-fixture.js).
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, loadWorkbench, reloadText } from "../../../core/load.js";
import { textFileOf } from "../../../core/text-file.js";
import { createSession } from "../session.js";
import { createEditor, rebuildWith } from "../../../core/editor.js";
import { frames } from "../../fixtures/bench.js";
import { hashText } from "../../../package/index.js";
import { env, errors } from "./examples-fixture.js";
import { routerPackage, routerWorkbench, ROUTER_EXAMPLE, ROUTER_GLUE } from "./holders-fixture.js";

const edit = (text, from, to) => {
  assert.ok(text.includes(from), `${from} is in the text`);
  return text.replace(from, to);
};
/** The line (from 1) and column of `part` in a text. */
const placeOf = (text, part) => {
  const lines = text.split("\n"), n = lines.findIndex((l) => l.includes(part));
  assert.ok(n >= 0, `${part} is in the text`);
  return [n + 1, lines[n].indexOf(part)];
};
/** A package with library modules added, listed in its manifest. */
async function withLib(files, lib) {
  const manifest = JSON.parse(files["wb-package.json"]);
  for (const [path, text] of Object.entries(lib)) manifest.files[path] = await hashText(text);
  manifest.lib = [...(manifest.lib ?? []), ...Object.keys(lib).filter((p) => !(manifest.lib ?? []).includes(p))];
  return { ...files, ...lib, "wb-package.json": JSON.stringify(manifest) };
}

// the example's high bell is made at the line and column of the library's low bell
const PARTS = `import { bell } from "./bell.grammar.js";
import { drum } from "./drum.grammar.js";




export const lowBell = () => bell("low")
    .size(3);
export const kick = () => drum("feet").tune(2);
`;
const EXAMPLE = `import { router } from "../router.grammar.js";
import { bell } from "../bell.grammar.js";
import { lowBell, kick } from "../parts.js";

export default () => {
  const low = lowBell();
  const high = bell("high")
    .size(3);
  const feet = kick();
  return router("desk")
    .instrument(low).instrument(high).instrument(feet)
    .route("one", low.in.ring)
    .route("two", feet.in.hit)
    .rate(4);
};
`;

const presetOf = async (parts = PARTS, example = EXAMPLE) => loadPreset({ packages: { router: await withLib(await routerPackage(example), { "parts.js": parts }) }, package: "router", example: "examples/two.js" }, env);

/** A loaded workbench with the editor a page has. */
function paged(loaded) {
  assert.deepEqual(errors(loaded), []);
  const f = frames();
  const said = [], staged = [], writes = [];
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
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: (next) => { current.loaded = next; } }),
  });
  current.session.start(); f.tick(0); f.tick(16);
  return { s: current.session, f, editor, said, staged, settle: () => Promise.all(writes) };
}

test("the reproduction's two calls are at one line and column", () => {
  assert.deepEqual(placeOf(PARTS, ".size(3)"), placeOf(EXAMPLE, ".size(3)"));
});

test("a wb-edit of a call a library function made is refused, naming the module, and the example's own call at that place is not written", async () => {
  for (const to of ["arg.low.size:0", "arg.low/low.size:0"]) {
    const d = paged(await presetOf());
    const no = d.s.viewEvent("desk", "wb-edit", { to, value: 6, phase: "commit" });
    await d.settle();
    assert.equal(d.editor.text, EXAMPLE, to);
    assert.equal(d.editor.canUndo, false);
    assert.deepEqual(no.map((x) => x.code), ["H011"], to);
    assert.match(no[0].message, /parts\.js/);
    assert.match(no[0].message, /examples\/two\.js/);
    assert.match(no[0].fix, /parts\.js/);
  }
});

test("the editor refuses the same commit, whoever hands it one", async () => {
  const d = paged(await presetOf());
  const r = await d.editor.write({ part: "desk", to: "arg.low.size:0", value: 6 });
  assert.deepEqual([r.ok, r.diagnostics.map((x) => x.code)], [false, ["H011"]]);
  assert.match(r.diagnostics[0].message, /parts\.js/);
  const all = await d.editor.writeAll("desk", [{ to: "arg.desk.rate:0", value: 6 }, { to: "arg.low.size:0", value: 6 }]);
  assert.deepEqual([all.ok, all.diagnostics.map((x) => x.code)], [false, ["H011"]]);
  assert.equal(d.editor.text, EXAMPLE);
});

test("the Controls and the Grip into the library's call are disabled, listed with the file and a fix", async () => {
  const d = paged(await presetOf());
  const forms = d.s.forms();
  assert.deepEqual(forms.map((c) => [c.name, c.disabled?.code]), [["desk.size", "H011"], ["desk.tune", "H011"]]);
  assert.match(forms[0].disabled.message, /parts\.js/);
  assert.deepEqual(d.s.page.grips().map((g) => [g.grip, g.disabled?.code]), [["stretch", "H011"]]);
  const listed = d.s.page.diagnostics.filter((x) => x.code === "H011");
  assert.equal(listed.length, 3);
  for (const x of listed) { assert.match(x.message, /parts\.js/); assert.match(x.fix, /parts\.js/); }
  assert.deepEqual(d.s.viewEvent("desk", "wb-grip", { grip: "stretch", at: [5, 0], phase: "commit" }).map((x) => x.code), ["H011"]);
  await d.settle();
  assert.equal(d.editor.text, EXAMPLE);
});

test("the example's own calls are written beside them, again after each write, an undo and a redo", async () => {
  const d = paged(await presetOf());
  const once = edit(EXAMPLE, ".size(3)", ".size(6)");
  const steps = [[{ to: "arg.high.size:0", value: 6 }, once], [{ to: "arg.desk.rate:0", value: 6 }, edit(once, ".rate(4)", ".rate(6)")], [{ to: "arg.high/high.size:0", value: 2 }, edit(edit(once, ".rate(4)", ".rate(6)"), ".size(6)", ".size(2)")]];
  for (const [commit, text] of steps) {
    assert.deepEqual(d.s.viewEvent("desk", "wb-edit", { ...commit, phase: "commit" }), []);
    await d.settle();
    assert.deepEqual(d.said, []);
    assert.equal(d.editor.text, text);
  }
  assert.equal((await d.editor.undo()).ok, true);
  assert.equal((await d.editor.redo()).ok, true);
  assert.equal((await d.editor.write({ part: "desk", to: "arg.high.size:0", value: 5 })).ok, true);
  assert.match(d.editor.text, /\.size\(5\)/);
  // and the library's call stays another file's in the rebuilt text
  assert.deepEqual(d.s.viewEvent("desk", "wb-edit", { to: "arg.low.size:0", value: 6, phase: "commit" }).map((x) => x.code), ["H011"]);
});

// a function another package exports from the module a composing file imports: here the bell's Grammar module itself
const lowBellAt = (grammar, line) => `${grammar}${"\n".repeat(line - grammar.split("\n").length)}export const lowBell = () => bell("low")
    .size(3);
`;
async function band(glue, size = 3) {
  const packages = await routerWorkbench();
  const manifest = JSON.parse(packages.bell["wb-package.json"]);
  const grammar = lowBellAt(packages.bell["bell.grammar.js"], BAND_LINE).replace(".size(3)", `.size(${size})`);
  manifest.files["bell.grammar.js"] = await hashText(grammar);
  packages.bell = { ...packages.bell, "bell.grammar.js": grammar, "wb-package.json": JSON.stringify(manifest) };
  return { grammar, loaded: await loadWorkbench({ packages, glue: { path: "workbench.js", text: glue } }, env) };
}
const BAND_GLUE = edit(edit(ROUTER_GLUE, 'import { bell } from "bell";', 'import { bell, lowBell } from "bell";'), `const low = bell("low")
    .size(3);
  const high = bell("high").size(4);`, `const low = lowBell(); const high = bell("high")
    .size(3);`);
/** The glue's line of the call before `.size(3)`, where the package's function makes its bell too. */
const BAND_LINE = placeOf(BAND_GLUE, 'bell("high")')[0];

test("a composing file's part from a package's exported function: its call is refused, naming the package's module, and the glue's are written", async () => {
  const { grammar, loaded } = await band(BAND_GLUE);
  assert.deepEqual(placeOf(grammar, ".size(3)"), placeOf(BAND_GLUE, ".size(3)"));
  const d = paged(loaded);
  const no = d.s.viewEvent("low", "wb-edit", { to: "arg.low.size:0", value: 5, phase: "commit" });
  await d.settle();
  assert.equal(d.editor.text, BAND_GLUE);
  assert.deepEqual(no.map((x) => x.code), ["H011"]);
  assert.match(no[0].message, /bell\/bell\.grammar\.js/);
  assert.match(no[0].message, /workbench\.js/);
  assert.deepEqual(d.s.viewEvent("high", "wb-edit", { to: "arg.high.size:0", value: 5, phase: "commit" }), []);
  await d.settle();
  assert.deepEqual(d.said, []);
  assert.equal(d.editor.text, edit(BAND_GLUE, ".size(3)", ".size(5)"));
});

test("a warning made in a package module is listed there, in a preset and in a composing file; the text's own stay on it", async () => {
  const where = (w) => w.diagnostics.filter((x) => x.code === "Q101").map((x) => [x.file, x.line]).sort();
  const preset = await presetOf(edit(PARTS, ".size(3)", ".size(7)"), edit(EXAMPLE, ".size(3)", ".size(8)"));
  assert.deepEqual(errors(preset), []);
  assert.deepEqual(where(preset), [["examples/two.js", placeOf(EXAMPLE, 'bell("high")')[0]], ["parts.js", placeOf(PARTS, 'bell("low")')[0]]]);
  assert.match(preset.diagnostics.find((x) => x.file === "parts.js").text, /parts\.js/);
  const { grammar, loaded: glue } = await band(edit(BAND_GLUE, ".size(3)", ".size(8)"), 7);
  assert.deepEqual(errors(glue), []);
  assert.deepEqual(where(glue), [["bell/bell.grammar.js", placeOf(grammar, 'bell("low")')[0]], ["workbench.js", BAND_LINE]]);
  // and the same after the text is built again
  const again = await reloadText(preset, preset.source, env);
  assert.deepEqual(where(again), where(preset));
});

test("a one-file Program that holds others writes its held calls", async () => {
  const w = await loadPreset({ packages: { router: await routerPackage() }, package: "router", example: "examples/two.js" }, env);
  const d = paged(w);
  assert.deepEqual(d.s.forms().map((c) => c.disabled?.code ?? null), [null, null]);
  assert.deepEqual(d.s.viewEvent("desk", "wb-edit", { to: "arg.low.size:0", value: 6, phase: "commit" }), []);
  await d.settle();
  assert.equal(d.editor.text, edit(ROUTER_EXAMPLE, ".size(3)", ".size(6)"));
});

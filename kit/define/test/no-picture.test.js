// @ts-nocheck: UI lambdas name state the Dialect declares, which TypeScript cannot see.
// A Dialect declares no picture (the view-is-the-web deletion plan, 2026-11-29): a package's picture is a view. Each
// declaration the older path took is refused with a code and one sentence that says what to write instead, since
// frozen records still show them; and each case here also builds the same Dialect or UI without the retired key.
// On the lens bench and the maze of the seams fixtures.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineUI, DefinitionError, DEFINE_CODES, UI_CODES, DATA_KINDS, dataFiles } from "../index.js";
import * as api from "../index.js";
import { RESERVED_LETTERS } from "../codes.js";
import { printKernel } from "../../ir/index.js";
import { lens, lensDecl } from "../fixtures/controls-dialects.js";
import { mazeDecl, mazeGrammar, GRID } from "../fixtures/seams-dialects.js";

/** The diagnostics a definition is refused with, or [] when it builds. @param {() => unknown} make */
function refused(make) {
  try { make(); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics;
  }
}
/** @param {(d: Record<string, any>) => void} change */
const dialect = (change) => refused(() => { const d = lensDecl(); change(d); defineDialect(d); });
const ui = (/** @type {unknown} */ decl) => refused(() => defineUI(lens(), decl));
const VIEW = /views: \{ <view>: \{ render: "\.\/<file>\.js" \} \}/;
/** One sentence, in placeholders, naming nothing the kit deleted. @param {string} tip */
function teaches(tip) {
  assert.match(tip, VIEW);
  assert.doesNotMatch(tip, /[.!?] [A-Z]/, `one sentence: ${tip}`);
  assert.doesNotMatch(tip, /Draw|draw list|colors|images|stage|canvas/i, tip);
}

test("a port whose seam is the retired picture seam is refused once (D025), out or in, with a tip that names a view", () => {
  const out = dialect((d) => { d.ports.out.picture = { seam: "Draw<16>@px", note: "a picture", each: "ops", from: () => [] }; });
  assert.deepEqual(out.map((d) => d.code), ["D025"], "one diagnostic, whatever other keys the port has");
  assert.deepEqual(out[0].path, ["ports", "out", "picture", "seam"]);
  assert.match(out[0].message, /output 'picture': "Draw<16>@px" is not a seam type: a Dialect declares no picture/);
  teaches(out[0].tip);
  const inn = dialect((d) => { d.ports.in.board = { seam: "Draw<16>@px", note: "a picture" }; });
  assert.deepEqual(inn.map((d) => d.code), ["D025"]);
  assert.deepEqual(inn[0].path, ["ports", "in", "board", "seam"]);
  teaches(inn[0].tip);
  // the same ports with a value seam build
  assert.deepEqual(dialect((d) => { d.ports.out.picture = { seam: "list<point2@px, 16>", note: "the points a view draws", from: () => [] }; }), []);
  assert.deepEqual(dialect((d) => { d.ports.in.board = { seam: "list<point2@px, 16>", note: "points", default: [] }; }), []);
});

test("colors and images are not Dialect keys: each is D001 with a tip that names a view, and no did-you-mean", () => {
  for (const [key, value] of [["colors", { ink: "#101010" }], ["images", { sheet: { size: [16, 16], note: "a sheet" } }]]) {
    const ds = dialect((d) => { d[key] = value; });
    assert.deepEqual(ds.map((d) => d.code), ["D001"], key);
    assert.deepEqual(ds[0].path, [key]);
    assert.match(ds[0].message, new RegExp(`defineDialect takes no key '${key}': a Dialect declares no picture`));
    assert.doesNotMatch(ds[0].message, /Did you mean/);
    assert.match(ds[0].tip, new RegExp(`^remove '${key}'`));
    assert.match(ds[0].tip, VIEW);
    assert.doesNotMatch(ds[0].tip, /[.!?] [A-Z]/, `one sentence: ${ds[0].tip}`);
  }
  assert.deepEqual(dialect(() => {}), [], "the same Dialect without either key builds");
  const d = defineDialect(lensDecl());
  assert.deepEqual(Object.keys(d.seams), ["out", "in", "frames", "edges", "inputs"], "a Dialect's seams hold ports, frames, edges and inputs");
});

test("a data file is text, json or csv: no kind names a picture, and a Dialect's data files are its files entries", () => {
  assert.deepEqual([...DATA_KINDS], ["text", "json", "csv"]);
  const ds = dialect((d) => { d.files = { sheet: { kind: "image", path: "art/sheet.png", note: "a sheet" } }; });
  assert.deepEqual(ds.map((d) => d.code), ["D034"]);
  assert.match(ds[0].message, /files\.sheet\.kind is "image"; a data file's kind is text, json or csv$/);
  assert.match(ds[0].tip, /^files: \{ <name>: \{ kind: "text" \| "json" \| "csv", path: "<path>", note: "<what it holds>" \} \}$/);
  assert.match(DEFINE_CODES.D034, /a kind other than text, json or csv,/);
  const built = defineDialect({ ...lensDecl(), files: { sheet: { kind: "json", path: "art/sheet.json", note: "a sheet" } } });
  assert.deepEqual(dataFiles(built), [{ path: "art/sheet.json", kind: "json", from: "files.sheet" }]);
});

test("a UI's stage shows no output: stage: { draw } is one U001 with a tip that names a view, and so is its pointer", () => {
  const draw = ui({ stage: { draw: "power" } });
  assert.deepEqual(draw.map((d) => d.code), ["U001"], "one diagnostic: not also a missing element");
  assert.deepEqual(draw[0].path, ["stage", "draw"]);
  assert.match(draw[0].message, /stage has no key 'draw': a package's picture is a view/);
  assert.match(draw[0].tip, VIEW);
  assert.doesNotMatch(draw[0].tip, /[.!?] [A-Z]/);
  const both = ui({ stage: { draw: "power", pointer: "word" } });
  assert.deepEqual(both.map((d) => [d.code, d.path.join(".")]), [["U001", "stage.draw"], ["U001", "stage.pointer"]]);
  const element = ui({ stage: { element: "lens-bench", module: "./lens-bench.js", pointer: "word" } });
  assert.deepEqual(element.map((d) => [d.code, d.path.join(".")]), [["U001", "stage.pointer"]]);
  assert.match(element[0].message, /stage has no key 'pointer': a view handles its own pointer/);
  assert.match(element[0].tip, /wb-control/);
  // the same UI with a view, and the same stage without the pointer, build
  assert.deepEqual(ui({ views: { bench: { render: "./bench.js" } } }), []);
  assert.deepEqual(ui({ stage: { element: "lens-bench", module: "./lens-bench.js" } }), []);
});

test("a tile shows readouts: a component of kind \"view\" is U002 with a tip that names a view", () => {
  const tiles = (/** @type {Record<string, unknown>} */ c) => ({ tiles: { t: { title: "T", place: { tabWith: "text" }, body: [c] } } });
  const ds = ui(tiles({ kind: "view", draw: "power", pointer: "word" }));
  assert.deepEqual(ds.map((d) => d.code), ["U002"]);
  assert.deepEqual(ds[0].path, ["tiles", "t", "body", 0, "kind"]);
  assert.match(ds[0].message, /"view" is not a component kind: a tile shows readouts, and a package's picture is a view/);
  assert.match(ds[0].tip, VIEW);
  assert.doesNotMatch(ds[0].tip, /[.!?] [A-Z]/);
  assert.deepEqual(ui(tiles({ kind: "stat", label: "T", value: "t" })), [], "the same tile with a readout builds");
});

test("a Grip needs a view with a frame, and its refusal says so", () => {
  const grip = { kind: "translate", at: (s) => [s.t, 0], to: () => "param.focus" };
  const ds = ui({ grips: { focus: grip } });
  assert.deepEqual(ds.map((d) => d.code), ["U018"]);
  assert.match(ds[0].message, /the Grip 'focus' needs a view with a frame: a view draws its Grips, in its frame/);
  assert.match(ds[0].tip, /views: \{ <view>: \{ …, frame: "<frame>" \} \}/);
  assert.deepEqual(ui({ views: { bench: { render: "./bench.js", frame: "px" } }, grips: { focus: grip } }), []);
});

test("the code tables and the exports name nothing of the retired path", () => {
  assert.ok(!Object.hasOwn(UI_CODES, "U014"), "U014 judged a stage's output and is retired, its number not reused");
  for (const text of [...Object.values(UI_CODES), ...Object.values(DEFINE_CODES)]) assert.doesNotMatch(text, /Draw|draw list/, text);
  assert.ok(!Object.hasOwn(api, "pointerSeam"));
  assert.ok(RESERVED_LETTERS.includes("J"), "J stays the kit's: the retired codes' numbers are not reused, and frozen records still print them");
});

test("a value output's lambda lowers to the same Kernel as before the picture path was cut", () => {
  const g = mazeGrammar(defineDialect(mazeDecl()));
  const low = g.lower(g("level").grid(GRID).control("(pl, pad) => { pl.dx = pad.left ? -1 : 0; }").build());
  assert.deepEqual(low.diagnostics.filter((d) => d.severity === "error"), []);
  assert.equal(printKernel(low.seams.outputs.player.kernel), [
    "kernel ports.out.player.from(s: {t: f64, score: f64, player: {x: f64, y: f64}, home: cell2, grid: [str; 64]}) -> [f64; 2] ; view",
    "  ; effects: none",
    "  return [s.player.x, s.player.y]",
    "",
  ].join("\n"));
  assert.deepEqual(Object.keys(low.seams), ["extents", "edges", "outputs"], "what a Program's seams lower to: boxes, edges and each output lambda");
});

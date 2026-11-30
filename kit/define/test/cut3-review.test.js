// @ts-nocheck: the Dialect's lambdas name state TypeScript cannot see, and builder chains are generated.
// Review probes of 907449e (leaf gZxU8R: Draw ports, the Draw seam and kit/draw deleted), by rev-cut3. A sequencer,
// not a founding example. What is pinned here was compared with the parent commit, cc416e0, by a differential the
// review ran (22,691 definitions and UIs, identical but for the intended wording): the refusals of the retired
// declarations must not reach a name that merely contains a retired word, each retired spelling is one diagnostic,
// and a value output lowers to the same Kernel. Every test here was green on its first run: each pins behavior the
// commit's own tests leave free (three mutants of ports.js's `retiredPicture` pattern pass kit/define's suite).
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineUI, DefinitionError, dataFiles, exact, list, struct, vector, enumOf, name, data, lambda } from "../index.js";
import { printKernel } from "../../ir/index.js";

/** A sequencer whose names merely contain the retired words: ports `draw`, `image` and `colors`, a frame `Draw`, an enum value 'Draw', record fields `draw` and `Draw`, a global `colors`, a data file `image`. */
const seqDecl = () => ({
  name: "seq",
  numberType: "f64",
  types: { roll2: vector(2, "f64") },
  spaces: { voice: { instance: "Voice" } },
  objects: {
    Voice: { label: "the voice (v)", members: { pitch: "f64", gate: { value: "f64", write: true }, draw: { value: "f64", write: true } } },
    Clock: { label: "the clock (ck)", members: { beat: "f64", image: "f64" } },
    Params: { label: "the params ($)", members: {} },
    Palette: { label: "colors", members: { drawn: "f64" } },
    In: { label: "the inputs (inp)", members: {} },
  },
  globals: { $: "Params", colors: "Palette", inp: "In" },
  inputs: { object: "In", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: { shape: { params: ["Voice", "Clock"], returns: "void", space: "voice", body: "block", may: ["write Voice"] } },
  params: { object: "Params", name: "$" },
  state: { t: "f64", playhead: "f64", tempo: "f64", cursor: "roll2", drawn: "f64", mode: enumOf(["Draw", "rest"]), notes: list(struct({ at: "roll2", len: "f64", draw: "bool" }), 64), steps: list("str", 16) },
  frames: {
    roll: { dims: 2, note: "beats by pitches; x right in beats, y up in semitones", extent: (record) => ({ min: [0, 0], max: [record.steps.length, 12] }) },
    beat: { dims: 1, note: "beats from the start of the pattern" },
    Draw: { dims: 2, note: "a frame that is merely named Draw" },
  },
  edges: () => [{ from: "roll", to: "Draw", scale: 8, offset: 4 }],
  ports: {
    in: {
      pointer: { seam: "point2@roll", default: [0, 0], note: "a value input merely named pointer" },
      image: { seam: "list<{ at: point2@roll, Draw: str }, 8>", default: [], note: "an input merely named image, with a field named Draw" },
    },
    out: {
      hit: { seam: "Event<{ at: point2@roll, kind: 'Draw' | 'rest', draw: bool, drawn: f64 }>", note: "a note that started this tick" },
      playhead: { seam: "point1@beat", from: "playhead", note: "where the playhead is" },
      draw: { seam: "point2@roll", from: (s) => [s.playhead, s.cursor.y], note: "the cell under the playhead; a port merely named draw" },
      image: { seam: "f64", from: "drawn", note: "a count; a port merely named image" },
      colors: { seam: "'Draw' | 'rest'", from: "mode", note: "the mode; a port merely named colors" },
      tempo: { seam: "f64@beat/s", from: (s) => s.tempo / 60, note: "beats per second" },
      cursor: { seam: "point2@Draw", from: "cursor", note: "the cursor in the frame named Draw" },
      notes: { seam: "list<{ at: point2@roll, len: f64@beat, draw: bool }, 64>", from: "notes", note: "every note" },
    },
  },
  files: { image: { kind: "json", path: "data/image.json", note: "a data file merely named image" } },
  text: (s) => `beat ${s.playhead}`,
});
const seqGrammar = (dialect) => defineGrammar(dialect, {
  root: "pattern", params: { slot: "param" },
  constructs: { pattern: { opens: [name()], slots: {
    param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
    steps: { kind: "decl", args: [data("string[]")], once: true, required: true },
    shape: { kind: "decl", args: [lambda("shape")], once: true, required: true },
  } } },
});
const seq = () => seqGrammar(defineDialect(seqDecl()));
/** @param {() => unknown} make */
function refused(make) {
  try { make(); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics.map((d) => `${d.code} ${d.path.join(".")}`);
  }
}
const dialect = (change) => refused(() => { const d = seqDecl(); change(d); defineDialect(d); });
const VIEW = 'views: { <view>: { render: "./<file>.js" } }';

test("names that merely contain a retired word build: ports draw, image, colors and pointer, a frame Draw, an enum value and fields named Draw, a global colors, a file image", () => {
  const d = defineDialect(seqDecl());
  assert.deepEqual(Object.keys(d.seams.out), ["hit", "playhead", "draw", "image", "colors", "tempo", "cursor", "notes"]);
  assert.deepEqual(Object.keys(d.seams.in), ["pointer", "image"]);
  assert.deepEqual(Object.keys(d.seams.frames), ["roll", "beat", "Draw"]);
  assert.equal(d.seams.out.hit.seamText, "Event<{ at: point2@roll, kind: 'Draw' | 'rest', draw: bool, drawn: f64 }>");
  assert.equal(d.seams.in.image.seamText, "list<{ at: point2@roll, Draw: str }, 8>");
  assert.equal(d.seams.out.cursor.seamText, "point2@Draw");
  assert.deepEqual(dataFiles(d), [{ path: "data/image.json", kind: "json", from: "files.image" }]);
  // a record whose first field is named Draw, and an enum whose first value is 'Draw', are seams too
  assert.deepEqual(dialect((x) => { x.ports.in.image.seam = "list<{ Draw: str, at: point2@roll }, 8>"; x.ports.out.colors.seam = "'Draw' | 'rest'"; }), []);
});

test("a Program of that Dialect lowers its value outputs to the Kernels the parent commit printed, with a param and an input named pointer and a global named colors", () => {
  const g = seq();
  const low = g.lower(g("p").param("pointer", { value: 3, min: 0, max: 8 }).steps(["x...", "..x."]).shape("(v, ck) => { v.gate = ck.image; v.draw = colors.drawn + inp.pointer.x; }").build());
  assert.deepEqual(low.diagnostics, []);
  assert.deepEqual(Object.keys(low.seams), ["extents", "edges", "outputs"]);
  assert.deepEqual(Object.keys(low.seams.outputs), ["draw", "tempo"]);
  const S = '{t: f64, playhead: f64, tempo: f64, cursor: roll2, drawn: f64, mode: "Draw"|"rest", notes: [{at: roll2, len: f64, draw: bool}; 64], steps: [str; 16]}';
  assert.equal(printKernel(low.seams.outputs.draw.kernel), `kernel ports.out.draw.from(s: ${S}) -> [f64; 2] ; view\n  ; effects: none\n  return [s.playhead, s.cursor.y]\n`);
  assert.equal(printKernel(low.seams.outputs.tempo.kernel), `kernel ports.out.tempo.from(s: ${S}) -> f64 ; view\n  ; effects: none\n  return div(s.tempo, 60)\n`);
  assert.deepEqual(low.seams.extents, { roll: { min: [0, 0], max: [2, 12] } });
  assert.deepEqual(low.seams.edges, [{ from: "roll", to: "Draw", edge: { scale: [8, 8], offset: [4, 4] } }]);
});

test("the retired picture seam is one D025 at the port's seam in each spelling a frozen record could hold, whatever keys sit beside it", () => {
  for (const seam of ["Draw<8>@roll", " Draw<8>@roll", "\tDraw <8> @ roll", "Draw", "Draw<8>", "Draw<0>@roll", "Draw<8>@nowhere"]) {
    assert.deepEqual(dialect((d) => { d.ports.out.picture = { seam, each: "notes", from: () => [], layer: 1 }; }), ["D025 ports.out.picture.seam"], JSON.stringify(seam));
    assert.deepEqual(dialect((d) => { d.ports.in.picture = { seam, default: [], required: true, bogus: 1, record: 5 }; }), ["D025 ports.in.picture.seam"], JSON.stringify(seam));
  }
  try { const d = seqDecl(); d.ports.in.picture = { seam: "Draw<8>@roll" }; defineDialect(d); assert.fail("built"); } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    assert.ok(e.diagnostics[0].tip.includes(VIEW), e.diagnostics[0].tip);
    assert.match(e.diagnostics[0].message, /^input 'picture': "Draw<8>@roll" is not a seam type/);
  }
  // two picture ports and both retired keys: one diagnostic each, no more
  assert.deepEqual(dialect((d) => { d.ports.out.a = { seam: "Draw<8>@roll" }; d.ports.out.b = { seam: "Draw<9>@roll" }; d.colors = 5; d.images = null; }), ["D001 colors", "D001 images", "D025 ports.out.a.seam", "D025 ports.out.b.seam"]);
});

test("a UI over that Dialect: views named stage, pointer and draw build; stage: { draw } is one U001 beside anything, and what was beside it is judged once draw is gone", () => {
  const el = { element: "seq-roll", module: "./seq-roll.js" };
  const ui = (decl) => refused(() => defineUI(seq(), decl));
  assert.deepEqual(ui({ views: { stage: { render: "./stage.js", frame: "roll" }, pointer: { render: "./pointer.js" }, draw: { render: "./draw.js", frame: "Draw" } } }), []);
  for (const beside of [{}, el, { element: "roll" }, { module: "./x.js" }, { zoom: 2, emits: [] }]) assert.deepEqual(ui({ stage: { draw: "draw", ...beside } }), ["U001 stage.draw"], JSON.stringify(beside));
  assert.deepEqual(ui({ stage: { draw: "draw", ...el, pointer: "hit" } }), ["U001 stage.draw", "U001 stage.pointer"]);
  assert.deepEqual(ui({ stage: { ...el, pointer: "hit" } }), ["U001 stage.pointer"]);
  // with draw removed, the element beside it is checked as any stage's
  assert.deepEqual(ui({ stage: { element: "roll" } }), ["U008 stage.element", "U008 stage.element"]);
  assert.deepEqual(ui({ stage: { module: "./x.js" } }), ["U001 stage", "U008 stage.module"]);
  assert.deepEqual(ui({ stage: { zoom: 2 } }), ["U001 stage.zoom", "U001 stage"]);
  // the stage that is left: kept on the UI as given, frozen; none is no key (the deleted ui-draw-stage.test.js pinned this)
  const built = defineUI(seq(), { stage: el });
  assert.deepEqual(built.stage, el);
  assert.ok(Object.isFrozen(built.stage));
  assert.ok(!("stage" in defineUI(seq(), {})));
});

test("Grips by how many frames the views draw in: none is U018, one needs no frame on the Grip, two need it, and a frame named Draw is a frame", () => {
  const grip = { kind: "translate", at: (s) => [s.playhead, 0], to: () => "param.pointer" };
  const ui = (views, g = grip) => refused(() => defineUI(seq(), { ...(views ? { views } : {}), grips: { g } }));
  const roll = { render: "./roll.js", frame: "roll" }, side = { render: "./side.js", frame: "Draw" }, plain = { render: "./plain.js" };
  assert.deepEqual(ui(null), ["U018 grips.g"]);
  assert.deepEqual(ui({ plain }), ["U018 grips.g"]);
  assert.deepEqual(ui({ roll, plain }), []);
  assert.deepEqual(ui({ roll, again: { render: "./again.js", frame: "roll" } }), [], "two views in one frame are one frame");
  assert.deepEqual(ui({ roll, side }), ["U018 grips.g"]);
  assert.deepEqual(ui({ roll, side }, { ...grip, frame: "Draw" }), []);
  assert.deepEqual(ui({ roll }, { ...grip, frame: "Draw" }), ["U018 grips.g.frame"]);
});

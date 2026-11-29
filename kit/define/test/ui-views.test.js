// @ts-nocheck: UI lambdas name state the Dialect declares, which TypeScript cannot see.
// The view contract's declarations (project/2026-11-29-view-contract-draft.md, leaf hGVLvu), on the lens bench and the
// synth, neither a founding example: `views` (a custom element, a label, a frame, checked reads), `layout` (tabs, split
// and stack over view names), a Grip drawn by a view, and the read-only `.view.<view>` handles every builder has.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineUI, DefinitionError, BuildError, UI_VIEW_CODES, UI_CODES, GENERATED_VIEWS, tabs, split, stack, isLayout, isHandle, defineDialect, defineGrammar, name, data } from "../index.js";
import { lens, synth, lensDecl } from "../fixtures/controls-dialects.js";
import { drawLens } from "./draw-lens.js";

/** @param {unknown} decl @param {any} [builder] @param {any} [options] */
function refused(decl, builder = lens(), options) {
  try { defineUI(builder, /** @type {any} */ (decl), options); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics;
  }
}
const codes = (/** @type {unknown} */ decl, /** @type {any} */ b, /** @type {any} */ o) => refused(decl, b, o).map((d) => d.code);

const bench = { element: "lens-bench", module: "./lens-bench.js", label: "Bench", frame: "px" };
const perf = { element: "lens-perf", module: "./lens-perf.js", label: "Performance" };
const record = () => lens()("b").surface({ radius: 10, gap: 1 }).build();
const STATE = Object.freeze({ t: 4, handles: 2, grips: Object.freeze([Object.freeze({ x: 1, y: 2, dx: 1, dy: 0, target: "arg.b.surface#0:0.radius" })]) });

test("the view codes are their own table, beside UI_CODES, and the generated views have names a layout can place", () => {
  assert.deepEqual(Object.keys(UI_VIEW_CODES), ["U021", "U022", "U023"]);
  for (const c of Object.keys(UI_VIEW_CODES)) assert.ok(!Object.hasOwn(UI_CODES, c), c);
  assert.deepEqual(GENERATED_VIEWS, ["editor", "diagnostics", "controls", "params", "readouts", "traces", "state", "text"]);
});

test("defineUI takes several views a package, each a custom element with an optional label, frame and reads, frozen", () => {
  const ui = defineUI(lens(), { views: { bench: { ...bench, reads: { handles: (s) => s.handles } }, perf } });
  assert.deepEqual(Object.keys(ui.views), ["bench", "perf"]);
  assert.equal(ui.views.bench.element, "lens-bench");
  assert.equal(ui.views.bench.frame, "px");
  assert.equal(ui.views.perf.label, "Performance");
  assert.ok(Object.isFrozen(ui.views) && Object.isFrozen(ui.views.bench) && Object.isFrozen(ui.views.bench.reads));
  assert.equal(ui.layout, undefined, "no layout given is none: the host tabs the views");
  assert.deepEqual(defineUI(lens(), {}).views, {}, "a UI with no views has none, and is shown by its text");
});

test("(the picture path's) a Draw stage stays beside views", () => {
  assert.equal(defineUI(drawLens(), { stage: { draw: "view" }, views: { perf } }).stage.draw, "view");
});

test("a view's element follows the tag rule as today (U008), across views and the stage", () => {
  assert.deepEqual(codes({ views: { bench: { ...bench, element: "bench" } } }), ["U008"], "no package prefix");
  assert.deepEqual(codes({ views: { bench: { element: "lens-bench" } } }), ["U008"], "no module");
  assert.deepEqual(codes({ views: { bench: { ...bench, module: "../other.js" } } }), ["U008"], "a module outside the package");
  assert.deepEqual(codes({ views: { bench, perf: { ...perf, element: "lens-bench" } } }), ["U008"], "one tag twice");
  assert.deepEqual(codes({ stage: { element: "lens-bench", module: "./lens-bench.js" }, views: { bench } }), ["U008"], "the stage's tag again");
  const text = (/** @type {string} */ p) => (p === "./lens-bench.js" ? 'customElements.define("lens-other", class extends HTMLElement {});' : null);
  assert.deepEqual(codes({ views: { bench } }, lens(), { moduleText: text }), ["U008"], "a module that does not define the tag");
  assert.deepEqual(codes({ views: { perf } }, lens(), { moduleText: text }), ["U008"], "a module that is not a file");
});

test("each malformed view is refused: U012 for a wrong form, U001 for a key, U021 for a name, a frame or a read's name", () => {
  const cases = [
    ["views not an object", { views: [] }, "U012"],
    ["a view not an object", { views: { bench: "lens-bench" } }, "U012"],
    ["a name that is no identifier", { views: { "my bench": bench } }, "U021"],
    ["a generated view's name", { views: { controls: bench } }, "U021"],
    ["an unknown key", { views: { bench: { ...bench, title: "Bench" } } }, "U001"],
    // U001 (a missing required key) until leaf X7ckxu: element is no longer required, since a view may declare render instead
    ["no element and no render", { views: { bench: { label: "Bench" } } }, "U021"],
    ["a label that is no string", { views: { bench: { ...bench, label: 3 } } }, "U012"],
    ["a frame that is no string", { views: { bench: { ...bench, frame: 2 } } }, "U021"],
    ["a frame the Dialect does not declare", { views: { bench: { ...bench, frame: "pix" } } }, "U021"],
    ["reads not an object", { views: { bench: { ...bench, reads: [] } } }, "U012"],
    ["a read that is not a lambda", { views: { bench: { ...bench, reads: { n: "t" } } } }, "U012"],
    ["a read's name that is no identifier", { views: { bench: { ...bench, reads: { "a-b": (s) => s.t } } } }, "U021"],
  ];
  for (const [label, decl, code] of cases) assert.deepEqual(codes(decl), [code], label);
  const frame = refused({ views: { bench: { ...bench, frame: "pix" } } })[0];
  assert.match(frame.message, /Did you mean 'px'\?/);
  assert.deepEqual(frame.path, ["views", "bench", "frame"]);
  // what must still work: the same view with the frame the Dialect declares
  assert.deepEqual(codes({ views: { bench } }), []);
});

test("a read is checked as a UI lambda is at defineUI (U007): it reads only declared state and assigns nothing of the run", () => {
  const v = (/** @type {Function} */ fn) => ({ views: { bench: { ...bench, reads: { r: fn } } } });
  assert.deepEqual(codes(v((s) => s.nothing)), ["U007"]);
  assert.deepEqual(codes(v((s) => { s.t = 1; return s.t; })), ["U007"]);
  assert.deepEqual(codes(v((s) => window.innerWidth)), ["U007"]);
  const d = refused(v((s) => s.nothing))[0];
  assert.deepEqual(d.path, ["views", "bench", "reads", "r"]);
  assert.deepEqual(codes(v((s, $) => s.t * 2)), []);
});

test("a read lowers against a Program to a number, a string, a bool, a vector, a struct or a bounded list of those", () => {
  const ui = defineUI(lens(), { views: { bench: { ...bench, reads: {
    number: (s) => s.t * 2,
    string: (s) => (s.t > 1 ? "late" : "early"),
    bool: (s) => s.handles > 1,
    pair: (s) => [s.t, s.handles],
    vector: (s) => vec2(s.t, s.handles),
    struct: (s) => ({ at: [s.t, s.handles], n: s.handles, on: s.t > 0 }),
    list: (s) => s.grips,
    lists: (s) => [{ x: s.t, y: 1 }, { x: s.handles, y: s.t }],
  } } } });
  const low = ui.lower(record());
  assert.deepEqual(low.diagnostics, []);
  const ids = Object.keys(low.kernels);
  for (const r of ["number", "string", "bool", "pair", "vector", "struct", "list", "lists"]) assert.ok(ids.includes(`views.bench.reads.${r}`), r);
  const c = ui.compile(record());
  assert.equal(c.ok, true);
  assert.deepEqual(c.reads("bench", STATE, {}), {
    number: 8, string: "late", bool: true, pair: [4, 2], vector: [4, 2],
    struct: { at: [4, 2], n: 2, on: true }, list: [{ x: 1, y: 2, dx: 1, dy: 0, target: "arg.b.surface#0:0.radius" }], lists: [{ x: 4, y: 1 }, { x: 2, y: 4 }],
  });
  assert.ok(Object.isFrozen(c.reads("bench", STATE, {}).struct.at), "what a read gives is frozen, as the state is");
  assert.deepEqual(c.reads("perf", STATE, {}), {}, "a view with no reads, or no such view, has none");
});

test("a read whose result is none of those shapes is U023 at lower, and its value is an error at its key, never a throw", () => {
  const ui = defineUI(lens(), { views: { bench: { ...bench, reads: {
    mixed: (s) => (s.t > 1 ? "late" : s.t),
    fine: (s) => s.t,
    count: (s) => s.grips.length,
  } } } });
  const low = ui.lower(record());
  assert.deepEqual(low.diagnostics.map((d) => [d.code, d.id]), [["U023", "views.bench.reads.mixed"]]);
  assert.match(low.diagnostics[0].message, /a number, a string, a bool, a vector, a struct or a bounded list/);
  assert.equal(low.kernels["views.bench.reads.mixed"], undefined);
  const c = ui.compile(record());
  assert.equal(c.ok, false);
  const got = c.reads("bench", STATE, {});
  assert.deepEqual([got.fine, got.count], [4, 1]);
  assert.match(got.mixed.error, /U023/);
  // a read that throws at run time (a state that is not the declared one) is an error at its key, and the others still read
  const broken = c.reads("bench", { t: 4 }, {});
  assert.equal(broken.fine, 4);
  assert.equal(typeof broken.count.error, "string");
});

test("layout: tabs, split and stack make frozen layout nodes over a package's own view names and the generated views", () => {
  const node = split("row", [2, 1], tabs("bench", "perf"), "controls");
  assert.ok(isLayout(node) && isLayout(node.items[0]) && !isLayout("bench") && !isLayout({ kind: "tabs", items: [] }));
  assert.ok(Object.isFrozen(node) && Object.isFrozen(node.items) && Object.isFrozen(node.fractions));
  assert.deepEqual(JSON.parse(JSON.stringify(node)), { kind: "split", direction: "row", fractions: [2, 1], items: [{ kind: "tabs", items: ["bench", "perf"] }, "controls"] });
  const ui = defineUI(lens(), { views: { bench, perf }, layout: node });
  assert.equal(ui.layout, node);
  const over = { ...perf, element: "lens-over", frame: "px" };
  assert.deepEqual(codes({ views: { bench, over }, layout: stack("bench", "over") }), [], "a stack of two views with frames");
  assert.deepEqual(codes({ views: { bench }, layout: "bench" }), [], "one view alone is a layout");
});

test("each malformed layout is U022, at its place in the tree", () => {
  const over = { ...perf, element: "lens-over", frame: "px" };
  const views = { bench, perf, over };
  const cases = [
    ["not a layout", { kind: "tabs", items: ["bench"] }],
    ["a view the UI does not declare", tabs("bench", "prf")],
    ["empty tabs", tabs()],
    ["a split's direction", split("sideways", [1, 1], "bench", "perf")],
    ["a split with one item", split("row", [1], "bench")],
    ["fractions that do not match the items", split("row", [1, 1, 1], "bench", "perf")],
    ["a fraction that is not a positive number", split("row", [1, 0], "bench", "perf")],
    ["fractions that are no list", split("row", 0.5, "bench", "perf")],
    ["a stack of one", stack("bench")],
    ["a stack holding a generated view", stack("bench", "controls")],
    ["a stack holding a layout", stack("bench", tabs("over"))],
    ["a stacked view with no frame", stack("bench", "perf")],
    ["a view placed twice", tabs("bench", split("column", [1, 1], "perf", "bench"))],
    ["a leaf that is neither a name nor a layout", tabs("bench", 3)],
  ];
  for (const [label, layout] of cases) assert.deepEqual(codes({ views, layout }), ["U022"], label);
  const d = refused({ views, layout: split("row", [1, 1], "bench", tabs("perf", "prf")) })[0];
  assert.deepEqual(d.path, ["layout", "items", 1, "items", 1]);
  assert.match(d.message, /Did you mean 'perf'\?/);
  // a builder's own handle is the glue's way to name a view; a package names its own by name
  const b = lens();
  assert.deepEqual(codes({ views, layout: tabs(b("x").view.bench) }, b), ["U022"]);
});

test("a Grip is drawn by a view with a frame: no Draw stage is needed, and with two frames the Grip says which", () => {
  const grip = { kind: "translate", at: (s) => [s.t, 0], to: () => "param.focus" };
  const ui = defineUI(lens(), { views: { bench }, grips: { focus: grip } });
  assert.deepEqual(Object.keys(ui.grips), ["focus"]);
  assert.deepEqual(codes({ views: { perf }, grips: { focus: grip } }), ["U018"], "no view declares a frame, and there is no Draw stage");
  assert.deepEqual(codes({ grips: { focus: grip } }), ["U018"], "as before: no Draw stage, no view");
  const two = () => defineGrammar(defineDialect({ ...lensDecl(), frames: { ...lensDecl().frames, mm: { dims: 2, note: "millimeters" } } }), { root: "bench", constructs: { bench: { opens: [name()], slots: { surface: { kind: "decl", args: [data({ radius: "number" })] } } } } });
  const views = { bench, side: { ...perf, frame: "mm" } };
  assert.deepEqual(codes({ views, grips: { focus: grip } }, two()), ["U018"], "two frames: which one is the Grip's?");
  assert.deepEqual(codes({ views, grips: { focus: { ...grip, frame: "mm" } } }, two()), []);
  assert.deepEqual(codes({ views, grips: { focus: { ...grip, frame: "px2" } } }, two()), ["U018"], "a frame no view draws in");
});

test("every builder has read-only .view.<view> handles, which name a view for a glue's layout and are not values", () => {
  const b = lens()("b");
  const h = b.view.bench;
  assert.ok(isHandle(h));
  assert.deepEqual([h.part, h.dialect, h.side, h.name], ["b", "lens", "view", "bench"]);
  assert.equal(h.toString(), "[handle b.view.bench]");
  assert.equal(b.view.bench, h, "one handle per name");
  assert.equal(b.surface({ radius: 1, gap: 1 }).view.bench, h, "on any builder of the chain");
  assert.throws(() => { "use strict"; b.view.bench = 1; });
  assert.throws(() => h.element, /S301/, "a handle is not the view");
  // the synth's Grammar has no slot named view either; calling .view(…) there is still the refusal a missing method gets
  assert.ok(isHandle(synth()("fm").view.face));
  assert.throws(() => synth()("fm").view({ zoom: 2 }), (e) => e instanceof BuildError && e.diagnostics[0].code === "B001" && /has no method "view"/.test(e.diagnostics[0].message));
  // a Grammar that has one keeps its method, and it answers handles too
  const withView = defineGrammar(defineDialect(lensDecl()), { root: "bench", constructs: { bench: { opens: [name()], slots: { view: { kind: "decl", args: [data({ zoom: "number" })] } } } } });
  const chain = withView("b").view({ zoom: 2 });
  assert.deepEqual(chain.build().view, [{ zoom: 2 }], "the slot's method still declares");
  assert.ok(isHandle(withView("c").view.bench));
});

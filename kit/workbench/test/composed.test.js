// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// What a host reads of a built workbench (composedOf, isWorkbench) and the one-part workbench of an example (presetOf).
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, defineUI } from "../../define/index.js";
import { page, composedOf, isWorkbench, presetOf, formatDiagnostic } from "../index.js";
import * as language from "../index.js";
import { codes, here, tiny, port, out, event, workbench } from "./helpers.js";

test("a workbench is told by its Dialect: another language's record that holds Programs is none", () => {
  const A = tiny("prod", {});
  const holder = A("h").use(A("a")).build();
  assert.equal(isWorkbench(holder), false);
  assert.equal(isWorkbench(null), false);
  assert.equal(isWorkbench({ name: "t" }), false);
  assert.throws(() => composedOf(holder), /workbench\(…\) Program/);
  const a = A("a");
  const built = workbench("t").part(a).show(a).build();
  assert.equal(isWorkbench(built), true);
  assert.equal(composedOf(built).composed.name, "t");
  assert.deepEqual(composedOf(built).plan, []);
});

/** A package with a view, a Control that plays an input and a keyed one. */
function knob() {
  const G = tiny("knob", { in: { volume: event("{ value: f64 }"), ratio: event("{ key: str, value: f64 }") } });
  defineUI(G, {
    views: { face: { element: "knob-face", module: "./face.js" } },
    controls: { volume: { kind: "number", min: 0, max: 1, value: 0 }, ratio: { kind: "number", min: 0, max: 1, value: 0, each: () => [{ key: "a" }] } },
  });
  return G;
}

test("presetOf shows the example's part and wires each Control to the input it plays, a keyed one as the part's own", () => {
  const G = knob();
  const built = run(() => presetOf(G("one")));
  assert.deepEqual(built.diagnostics, []);
  const { composed } = composedOf(built.record);
  assert.equal(composed.name, "knob");
  assert.equal(composed.show, "one");
  assert.equal(composed.layout.kind, "tabs");
  assert.deepEqual(composed.wires.map((w) => `${w.from} → ${w.to}`), ["page.out.volume → one.in.volume", "page.out.one.ratio → one.in.ratio"]);
  assert.deepEqual(composed.parts.map((p) => p.name), ["page", "one"]);
  assert.equal(built.programs.one.record, composed.parts[1].record);
});

test("presetOf takes a name, and wires no Control where wirePage is false: each is then S120", () => {
  const G = knob();
  const built = run(() => presetOf(G("one"), { name: "bench", wirePage: false }));
  assert.deepEqual(codes(built.diagnostics), ["S120", "S120"]);
  assert.equal(composedOf(built.record).composed.name, "bench");
  assert.deepEqual(composedOf(built.record).composed.wires, []);
});

test("what the check says of a preset is placed at the example's opening", () => {
  const G = tiny("lone", { in: { i: port("str") }, out: { o: out("f64") } });
  const line = here(); const chain = G("one");
  const ds = presetOf(chain).check();
  assert.deepEqual(codes(ds), ["S113"]);
  // a warning, since the example runs alone (Ben, 2026-11-30)
  assert.equal(ds[0].severity, "warning");
  assert.equal(ds[0].loc.start.line, line);
  assert.match(ds[0].file, /composed\.test\.js$/);
  assert.match(formatDiagnostic(ds[0]), /composed\.test\.js:\d+: S113 [\s\S]*\n {2}to: {3}one\.in\.i {2}str {2}\(lone\)\n {2}fix: in a workbench file wire one/);
});

test("presetOf takes a Program's builder chain", () => {
  assert.throws(() => presetOf(page), TypeError);
});

test("what a workbench file and a host import: workbench and page are the only builders, and nothing stacks pictures", () => {
  assert.deepEqual(Object.keys(language).sort(), [
    "ANCHORS", "CATCH_UP", "CLOCKS", "CLOCK_DEFAULT", "MIN_FRAME", "NOMINAL_FRAME", "PAGE", "WORKBENCH", "WORKBENCH_CODES",
    "catchUpOf", "composedOf", "formatDiagnostic", "isPagePart", "isWorkbench", "page", "pageRuntimeFor", "planOf", "presetOf",
    "queueProblems", "reachOf", "replan", "stackPlan", "stepsIn", "viewAddress", "workbench",
  ]);
});

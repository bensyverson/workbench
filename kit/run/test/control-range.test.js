// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// A control input's record against what its Control declares beyond the seam (issue lLKfZP; the view contract draft's
// seam rule 3): a number's value inside min and max, a text's length in code points within max (256 when it declares
// none), refused with N012 where every input is accepted (run.input, run.inputNow, a log handed to createRun), never
// clamped. A synth's tempo and patch name, not a game pad.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay, RunError, controlRangeProblem, TEXT_MAX } from "../index.js";
import { workbench, page } from "../../workbench/index.js";
import { defineUI, list } from "../../define/index.js";
import { tiny, composedFrom } from "./helpers.js";

function synth() {
  const t = tiny("synth", {
    state: { tempo: list("f64", 100), names: list("str", 100), ratios: list("str", 100) }, inputs: false,
    ports: { in: { tempo: { seam: "Event<{ value: f64 }>" }, patch: { seam: "Event<{ value: str }>" }, memo: { seam: "Event<{ value: str }>" }, ratio: { seam: "Event<{ key: str, value: f64 }>" } } },
  }, {
    clock: () => ({ tick: 1 / 4 }), events: { in: { tempo: 4, patch: 4, memo: 4, ratio: 4 } },
    init: () => ({ tempo: [], names: [], ratios: [] }),
    step: (s, c) => ({ tempo: [...s.tempo, ...c.inputs.tempo.map((r) => r.value)], names: [...s.names, ...c.inputs.patch.map((r) => r.value), ...c.inputs.memo.map((r) => r.value)], ratios: [...s.ratios, ...c.inputs.ratio.map((r) => `${r.key}=${r.value}`)] }),
  });
  const ui = defineUI(t.grammar, { controls: {
    tempo: { kind: "number", min: 40, max: 240, value: 120 },
    patch: { kind: "text", max: 4 },
    memo: { kind: "text" },
    ratio: { kind: "number", min: 0.25, max: 16, value: 1, each: () => [{ key: "a" }, { key: "b", max: 32 }] },
  } });
  const p = t.grammar("fm");
  const packages = [{ name: "synth", ui }];
  const composed = composedFrom(workbench("play").part(p).wire(page.out.tempo, p.in.tempo).wire(page.out.patch, p.in.patch).wire(page.out.memo, p.in.memo).wire(page.out.ratio, p.in.ratio).show("state"));
  return { composed, runtimes: [t.runtime] };
}
const tempo = (value, T) => ({ kind: "control", ...(T === undefined ? {} : { T }), part: "page", name: "tempo", value: { value } });
const text = (name, value, T) => ({ kind: "control", ...(T === undefined ? {} : { T }), part: "page", name, value: { value } });
/** The refusal of one input, or null when it was logged. */
const refusal = (run, e, how = "input") => { try { run[how](e); return null; } catch (x) { assert.ok(x instanceof RunError, String(x)); return x.diagnostics[0]; } };

test("a number Control's record outside its declared min and max is refused with N012, and nothing is logged", () => {
  const s = synth();
  const run = createRun(s.composed, { runtimes: s.runtimes });
  for (const v of [241, 39.999, 240.00000000000003, 1e9, -1]) {
    const d = refusal(run, tempo(v, 0.1));
    assert.equal(d?.code, "N012", String(v));
    assert.match(d.message, /tempo/);
    assert.match(d.message, /40/); assert.match(d.message, /240/);
    assert.match(d.message, /not logged/);
  }
  for (const v of [NaN, Infinity, -Infinity]) assert.equal(refusal(run, tempo(v, 0.1))?.code, "N012", `${v}: the seam refuses it`);
  assert.deepEqual(run.log.inputs, []);
});

test("a number Control's record in range is logged: the boundary values at exactly min and max, and one between", () => {
  const s = synth();
  const run = createRun(s.composed, { runtimes: s.runtimes });
  assert.equal(refusal(run, tempo(40, 0.1)), null, "exactly min");
  assert.equal(refusal(run, tempo(240, 0.2)), null, "exactly max");
  assert.equal(refusal(run, tempo(120.5, 0.3)), null);
  run.runUntil(1);
  assert.deepEqual(run.state("fm").tempo, [40, 240, 120.5], "as sent: the run clamps and rounds nothing");
});

test("the check is where inputs are accepted: run.inputNow refuses the same record", () => {
  const s = synth();
  const run = createRun(s.composed, { runtimes: s.runtimes });
  assert.equal(refusal(run, tempo(999), "inputNow")?.code, "N012");
  assert.equal(refusal(run, tempo(60), "inputNow"), null);
  assert.equal(run.log.inputs.filter((e) => e.kind === "control").length, 1);
});

test("a text Control's max is counted in code points, not UTF-16 units; one over is N012", () => {
  const s = synth();
  const run = createRun(s.composed, { runtimes: s.runtimes });
  const four = "a😀é𝄞";
  assert.equal(four.length, 6, "six UTF-16 units");
  assert.equal(refusal(run, text("patch", four, 0.1)), null, "four code points fit max 4");
  assert.equal(refusal(run, text("patch", "", 0.2)), null);
  assert.equal(refusal(run, text("patch", "abcd", 0.3)), null, "exactly max");
  const d = refusal(run, text("patch", "abcde", 0.4));
  assert.equal(d?.code, "N012");
  assert.match(d.message, /5 characters/); assert.match(d.message, /max(imum)? (of )?4/);
  assert.equal(refusal(run, text("patch", "😀😀😀😀😀", 0.4))?.code, "N012", "five code points");
  run.runUntil(1);
  assert.deepEqual(run.state("fm").names, [four, "", "abcd"]);
});

test("a text Control that declares no max holds the kind's default, 256 code points", () => {
  const s = synth();
  const run = createRun(s.composed, { runtimes: s.runtimes });
  assert.equal(TEXT_MAX, 256);
  assert.equal(refusal(run, text("memo", "😀".repeat(256), 0.1)), null, "256 code points, 512 units");
  assert.equal(refusal(run, text("memo", "x".repeat(257), 0.2))?.code, "N012");
});

test("a keyed Control's range is each instance's, which the run cannot know: its record is checked by the seam alone here", () => {
  const s = synth();
  const run = createRun(s.composed, { runtimes: s.runtimes });
  assert.equal(refusal(run, { kind: "control", T: 0.1, part: "page", name: "fm.ratio", value: { key: "b", value: 20 } }), null, "instance b declares max 32");
  assert.equal(refusal(run, { kind: "control", T: 0.2, part: "page", name: "fm.ratio", value: { key: "b", value: "x" } })?.code, "N012", "the seam still judges it");
});

test("controlRangeProblem: the declared range of one record, as text or null (what the run and the page's keyed instances share)", () => {
  assert.equal(controlRangeProblem({ kind: "number", min: 0, max: 10 }, { value: 10 }), null);
  assert.equal(controlRangeProblem({ kind: "number", min: 0, max: 10 }, { value: 0 }), null);
  assert.match(controlRangeProblem({ kind: "number", min: 0, max: 10 }, { value: 10.5 }), /above the maximum 10/);
  assert.match(controlRangeProblem({ kind: "number", min: 0, max: 10 }, { value: -0.5 }), /below the minimum 0/);
  assert.equal(controlRangeProblem({ kind: "text", max: 2 }, { value: "😀😀" }), null);
  assert.match(controlRangeProblem({ kind: "text", max: 2 }, { value: "abc" }), /3 characters/);
  for (const kind of ["buttons", "toggle", "vector", "color", "choice", "pick", "points", "triggers"]) assert.equal(controlRangeProblem({ kind, min: 0, max: 1 }, { value: 99 }), null, `${kind}: the seam alone`);
  assert.equal(controlRangeProblem({ kind: "number" }, { value: 5 }), null, "a declaration with no bounds refuses nothing");
});

test("a text or number Control's refusal says the refused size, the limit and what to change", () => {
  const long = controlRangeProblem({ kind: "text", max: 4000 }, { value: "x".repeat(4005) }) ?? "";
  assert.match(long, /4005 characters/);
  assert.match(long, /maximum of 4000/);
  assert.match(long, /raise the Control's max to at least 4005, or send at most 4000 characters/);
  assert.equal(controlRangeProblem({ kind: "text", max: 4000 }, { value: "x".repeat(4000) }), null, "exactly max fits");
  assert.match(controlRangeProblem({ kind: "text" }, { value: "x".repeat(300) }) ?? "", /declare max: 300 or more on the Control \(it holds 256 when it declares none\), or send at most 256 characters/);
  assert.match(controlRangeProblem({ kind: "number", min: 0, max: 10 }, { value: 10.5 }) ?? "", /raise the Control's max to at least 10\.5, or send a value from 0 to 10/);
  assert.match(controlRangeProblem({ kind: "number", min: 0, max: 10 }, { value: -0.5 }) ?? "", /lower the Control's min to at most -0\.5, or send a value from 0 to 10/);
});

test("a log recorded before the check that holds an out-of-range record is refused when it is handed to createRun, and so a replay of it throws N012", () => {
  const s = synth();
  const good = createRun(s.composed, { runtimes: s.runtimes });
  good.input(tempo(100, 0.1));
  good.runUntil(1);
  const record = good.record();
  assert.equal(replay(s.composed, { runtimes: s.runtimes }, record).ok, true, "a log of in-range records replays as before");
  // the same log as an older kit could have recorded it: the record out of range
  const old = structuredClone(record);
  old.log.inputs.find((e) => e.kind === "control").value.value = 999;
  assert.throws(() => replay(s.composed, { runtimes: s.runtimes }, old), (x) => x instanceof RunError && x.diagnostics[0].code === "N012");
  assert.throws(() => createRun(s.composed, { runtimes: s.runtimes, inputs: old.log.inputs }), (x) => x instanceof RunError && x.diagnostics[0].code === "N012");
});

// @ts-nocheck: the fixture Grammar is built at run time, so its builder chains are untyped.
// An argument edit sent to an example run alone (a `rebuild` input: examplePreset's build with `args`) stays when a
// build-time param rebuilds the part, on the call it was made on; one whose call the new params take away is said
// (N020). The fixture is a shelf of weights, which is no game and no founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../../run/index.js";
import { data, name, opt, run as build } from "../../define/index.js";
import { tiny } from "../../run/test/helpers.js";
import { examplePreset } from "../index.js";

const shelf = tiny("shelf", {
  state: { held: "str" }, inputs: false, ports: { out: {}, in: {} },
  slots: {
    param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
    weight: { kind: "decl", args: [data({ grams: data("number", { min: 1, max: 99 }), label: "string" })] },
  },
}, {
  clock: () => ({ tick: 1 / 4 }),
  init: (record) => ({ held: (record.weight ?? []).map((w) => `${w.label}:${w.grams}`).join(" ") }),
  step: (s) => s,
});

/** `n` spare weights before the brass one, so its address moves with `n`; the lead one is there while `n` is under 3. */
const program = ($) => {
  let c = shelf.grammar("s").param("n", { value: 1, min: 0, max: 5 });
  for (let i = 0; i < $.n; i++) c = c.weight({ grams: 1, label: "spare" });
  c = c.weight({ grams: 10, label: "brass" });
  return $.n < 3 ? c.weight({ grams: 20, label: "lead" }) : c;
};

const BRASS = "s.weight#1:0.grams";
const LEAD = "s.weight#2:0.grams";

function opened() {
  const p = examplePreset("shelf", program);
  assert.ok(p.composed);
  const part = p.composed.parts.find((x) => x.name === "s");
  const run = createRun(p.composed, { runtimes: [shelf.runtime], build: p.build });
  const edit = (args, T) => run.input({ kind: "rebuild", T, part: "s", record: p.build("s", {}, { args }) });
  const set = (n, T) => run.input({ kind: "param", T, part: "s", name: "n", value: n });
  return { p, part, run, edit, set };
}
const held = (run) => run.state("s").held;
const n020 = (run) => run.diagnostics.filter((d) => d.code === "N020");

test("an argument edit stays when a build-time param rebuilds the part", () => {
  const { run, edit, set } = opened();
  edit({ [BRASS]: 55 }, 0.25);
  set(2, 0.5);
  run.runUntil(1);
  assert.equal(held(run), "spare:1 spare:1 brass:55 lead:20");
  assert.deepEqual(run.diagnostics, []);
});

test("it stays on its own call when that call's address moves, through further param changes", () => {
  const { run, edit, set } = opened();
  edit({ [BRASS]: 55, [LEAD]: 66 }, 0.25);
  set(2, 0.5);
  set(0, 0.75);
  run.runUntil(1);
  assert.equal(held(run), "brass:55 lead:66");
  assert.deepEqual(run.diagnostics, []);
});

test("an edit whose call the new params take away is dropped and said, and the param and the other edits apply", () => {
  const { run, edit, set } = opened();
  edit({ [BRASS]: 55, [LEAD]: 66 }, 0.25);
  set(3, 0.5);
  run.runUntil(1);
  assert.equal(held(run), "spare:1 spare:1 spare:1 brass:55");
  assert.equal(run.params("s").n, 3);
  const said = n020(run);
  assert.equal(said.length, 1);
  assert.equal(said[0].severity, "warning");
  assert.equal(said[0].part, "s");
  assert.match(said[0].message, /s\.weight#2:0\.grams/);
  assert.doesNotMatch(said[0].message, /weight#1/);
  // what was dropped stays dropped: bringing the call back brings the text's value
  run.input({ kind: "param", T: 1.25, part: "s", name: "n", value: 1 });
  run.runUntil(1.5);
  assert.equal(held(run), "spare:1 brass:55 lead:20");
  assert.equal(n020(run).length, 1);
});

test("a log written to text replays to the same states and records", () => {
  const { p, run, edit, set } = opened();
  edit({ [BRASS]: 55, [LEAD]: 66 }, 0.25);
  set(2, 0.5);
  set(4, 0.75);
  run.runUntil(1);
  const record = JSON.parse(JSON.stringify(run.record()));
  const again = replay(p.composed, { runtimes: [shelf.runtime], build: p.build }, record);
  assert.equal(again.ok, true, JSON.stringify(again.diagnostics));
  assert.equal(held(again.run), "spare:1 spare:1 spare:1 spare:1 brass:55");
});

test("after a rewind past a param change, the next one keeps the edit", () => {
  const { run, edit, set } = opened();
  edit({ [BRASS]: 55 }, 0.25);
  set(2, 0.75);
  run.runUntil(1);
  run.rewind(0.5);
  assert.equal(held(run), "spare:1 brass:55 lead:20");
  set(2, 0.75);
  run.runUntil(1);
  assert.equal(held(run), "spare:1 spare:1 brass:55 lead:20");
});

test("putting back the record from before the edit takes the edit with it", () => {
  const { part, run, edit, set } = opened();
  edit({ [BRASS]: 55 }, 0.25);
  run.input({ kind: "rebuild", T: 0.5, part: "s", record: part.record });
  set(2, 0.75);
  run.runUntil(1);
  assert.equal(held(run), "spare:1 spare:1 brass:10 lead:20");
  assert.deepEqual(run.diagnostics, []);
});

/** A shelf whose weights may take a tag, an argument most calls leave out. */
const tagged = tiny("tagged", {
  state: { held: "str" }, inputs: false, ports: { out: {}, in: {} },
  slots: {
    param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
    weight: { kind: "decl", args: [data({ grams: data("number", { min: 1, max: 99 }), label: "string" }), opt(data({ code: "number" }))] },
  },
}, {
  clock: () => ({ tick: 1 / 4 }),
  init: (record) => ({ held: record.weight.map((w) => [w].flat()).map(([w, tag]) => `${w.label}:${w.grams}${tag ? `#${tag.code}` : ""}`).join(" ") }),
  step: (s) => s,
});

/** The state after `args` are edited in and the param `n` goes from 1 to `to`, with what the run said. */
function after(dialect, program, args, to) {
  const p = examplePreset(dialect.runtime.dialect.name, program);
  assert.ok(p.composed);
  const run = createRun(p.composed, { runtimes: [dialect.runtime], build: p.build });
  run.input({ kind: "rebuild", T: 0.25, part: "s", record: p.build("s", {}, { args }) });
  run.input({ kind: "param", T: 0.5, part: "s", name: "n", value: to });
  run.runUntil(1);
  return { held: held(run), said: run.diagnostics.map((d) => d.code) };
}

test("an edit on an optional argument follows its call past one that leaves the argument out", () => {
  const optional = ($) => {
    let c = tagged.grammar("s").param("n", { value: 1, min: 0, max: 5 }).weight({ grams: 1, label: "plain" });
    if ($.n > 1) c = c.weight({ grams: 2, label: "new" });
    return c.weight({ grams: 10, label: "brass" }, { code: 1 });
  };
  const r = after(tagged, optional, { "s.weight#1:1.code": 55 }, 2);
  assert.equal(r.held, "plain:1 new:2 brass:10#55");
  assert.deepEqual(r.said, []);
});

test("where the program builds only with an edit, another edit still goes to its own call", () => {
  const needs = ($) => {
    let c = shelf.grammar("s").param("n", { value: 1, min: 0, max: 5 }).weight({ grams: $.n === 3 ? 500 : 5, label: "heavy" });
    if ($.n === 3) c = c.weight({ grams: 2, label: "new" });
    return c.weight({ grams: 10, label: "brass" });
  };
  const r = after(shelf, needs, { "s.weight#0:0.grams": 7, "s.weight#1:0.grams": 55 }, 3);
  assert.equal(r.held, "heavy:7 new:2 brass:55");
  assert.deepEqual(r.said, []);
});

test("a record built with no override carries none", () => {
  const record = build(program).record;
  assert.ok(record);
  const { run, set } = opened();
  set(2, 0.25);
  run.runUntil(0.5);
  assert.equal(held(run), "spare:1 spare:1 brass:10 lead:20");
  assert.equal("overrides" in run.log.inputs[0], false);
});

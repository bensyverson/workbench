// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// Text edits on the timeline (project/2026-12-02-timeline-holds-the-program-design.md, stage 1): a rebuild input may
// carry the Program's text its edit put in force (`text`, and the host's `edit` number). The run holds the last one
// applied (`run.edited`), hands it to the host's build, keeps it through checkpoints and the later history, and an
// edit's rebuilds are all in force at one stamp. The invariants, quoted from the brief:
//   "a run is a pure function of the composed record, its params and its input log"
//   "scrubbing and then Resume yields the same state, text and values as never having scrubbed"
//   "a scrub logs nothing new and discards nothing"
//   "an edit that fails to apply leaves run, log, later history and text as they were"
// On two small Dialects of kit/run's tests, neither a founding example, with a tick clock and with none.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { run as runProgram } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { qText, toNumber } from "../../define/rational.js";
import { tiny, composedFrom } from "./helpers.js";

const kinds = { tick: { tick: 1 / 8 }, none: { demand: true } };

/**
 * A part whose build-time param `level` is read by its text (text "a" builds size level * 10, "b" level * 100), beside
 * a second part, so an edit is two rebuilds. The host's build is a function of the text it is handed.
 */
function scene(clock) {
  const runtime = { clock: () => kinds[clock], init: (r) => { if (r.size === 1300) throw new Error("13 is unlucky"); return { built: r.size ?? -1, n: 0 }; }, step: (s, c) => ({ built: s.built, n: s.n + c.params.v }) };
  const C = tiny("cons", { state: { built: "f64", n: "f64" }, inputs: false, ports: { out: {}, in: {} } }, runtime);
  const D = tiny("other", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => kinds[clock], init: (r) => ({ built: r.size ?? -1 }), step: (s) => s });
  const program = (factor, V = 1) => ($) => C.grammar("b").param("level", { value: 1 }).param("v", { value: V }).size($.level * factor);
  const built = (factor, values = {}, V) => runProgram(program(factor, V), { values }).record;
  const second = (size) => D.grammar("d").size(size).build();
  const factors = { a: 10, b: 100 };
  let w = workbench("w").part(program(10)({ level: 1 })).part(D.grammar("d").size(1));
  if (clock === "none") w = w.clock("none");
  const composed0 = composedFrom(w.show("state"));
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "b" ? { ...p, record: built(10) } : p)) };
  const asked = [];
  const build = (_part, params, more) => { asked.push(more?.text ?? null); return built(factors[more?.text ?? "a"], params); };
  const options = { runtimes: [C.runtime, D.runtime], build };
  /** An edit that puts `text` in force: both parts rebuilt. */
  const edit = (text, n, params = {}) => [
    { kind: "rebuild", part: "b", record: built(factors[text], params), text, edit: n },
    { kind: "rebuild", part: "d", record: second(factors[text]), text, edit: n },
  ];
  const level = (value) => ({ kind: "param", part: "b", name: "level", value });
  return { composed, options, edit, level, asked, built, second };
}
const sig = (run) => JSON.stringify({ hashes: run.hashes, builds: run.builds, log: run.log.inputs, T: qText(run.T), edited: run.edited });
const replays = (composed, options, run) => {
  const r = replay(composed, options, JSON.parse(JSON.stringify(run.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.edited, run.edited, "the replay holds the same text");
};
const sizes = (run) => [run.state("b").built, run.state("d").built];

for (const clock of ["tick", "none"]) {
  /** A run that plays, takes the edit "b", plays on, and sets the build-time param. */
  function played() {
    const t = scene(clock);
    const run = createRun(t.composed, t.options);
    run.runUntil(0.5);
    run.inputNow({ kind: "param", part: "b", name: "v", value: 2 });
    run.runUntil(1);
    const before = run.seconds;
    assert.deepEqual(run.rebuildNow(t.edit("b", 1)), []);
    const at = run.seconds;
    run.runUntil(1.5);
    run.inputNow(t.level(2));
    run.runUntil(2);
    return { ...t, run, before, at };
  }

  test(`clock ${clock}: a rebuild with a text puts it in force, and a build-time param after it builds from that text`, () => {
    const { run, composed, options, asked } = played();
    assert.deepEqual(run.edited, { text: "b", edit: 1 });
    assert.deepEqual(sizes(run), [200, 100]);
    assert.equal(asked.at(-1), "b");
    replays(composed, options, run);
  });

  test(`clock ${clock}: scrubbing back before the edit shows the text of that moment, and forward again the edit's`, () => {
    const { run, composed, options, before, at } = played();
    const was = sig(run), head = run.T;
    run.rewind(before / 2, { keepLater: true });
    assert.equal(run.edited, null, "no edit is in force there");
    assert.deepEqual(sizes(run), [10, 1]);
    replays(composed, options, run);
    run.rewind(0, { keepLater: true });
    run.runUntil(at);
    assert.deepEqual(run.edited, { text: "b", edit: 1 });
    assert.deepEqual(sizes(run), [100, 100]);
    run.runUntil(head);
    assert.equal(sig(run), was, "scrubbing and then running forward yields the same run as never having scrubbed");
    replays(composed, options, run);
  });

  test(`clock ${clock}: an edit's rebuilds are all in force at one stamp`, () => {
    const { run } = played();
    const stamps = run.log.inputs.filter((e) => e.kind === "rebuild").map((e) => e.T);
    assert.equal(stamps.length, 2);
    assert.equal(stamps[0], stamps[1]);
  });

  test(`clock ${clock}: an edit that fails leaves run, log, later history and text as they were`, () => {
    const { run, composed, options, edit, built, before } = played();
    const stands = () => ({ sig: sig(run), later: run.later, T: run.T, sizes: sizes(run) });
    run.rewind(before, { keepLater: true });
    const was = stands();
    const [first, second] = edit("a", 2);
    assert.equal(run.rebuildNow([first, { ...second, part: "b", record: { ...built(10), size: 1300 } }]).length, 1);
    assert.deepEqual(stands(), was);
    assert.throws(() => run.rebuildNow([first, { ...second, part: "nobody" }]), /nobody/);
    assert.deepEqual(stands(), was);
    run.runUntil(2);
    replays(composed, options, run);
  });

  test(`clock ${clock}: an edit made from an earlier point discards the later history, its text edits included`, () => {
    const { run, composed, options, edit, before } = played();
    run.rewind(before / 2, { keepLater: true });
    assert.deepEqual(run.rebuildNow(edit("a", 2)), []);
    assert.equal(run.later, null);
    run.runUntil(3);
    assert.deepEqual(run.edited, { text: "a", edit: 2 });
    assert.deepEqual(run.log.inputs.filter((e) => e.kind === "rebuild").map((e) => e.edit), [2, 2]);
    replays(composed, options, run);
  });
}

test("the later history holds a rebuild with no text too (a preview, or the way back from one)", () => {
  const { composed, options, built } = scene("tick");
  const run = createRun(composed, options);
  run.runUntil(0.5);
  run.inputNow({ kind: "rebuild", part: "b", record: built(10, { level: 3 }) });
  run.runUntil(0.75);
  run.inputNow({ kind: "rebuild", part: "b", record: built(10) });
  run.runUntil(1);
  const was = sig(run);
  run.rewind(0.6, { keepLater: true });
  assert.equal(run.state("b").built, 30);
  run.runUntil(run.later);
  assert.equal(sig(run), was);
  replays(composed, options, run);
});

test("a run with no text edit hands the build no text, and its edited is null", () => {
  const { composed, options, level, asked } = scene("tick");
  const run = createRun(composed, options);
  run.runUntil(0.5);
  run.inputNow(level(4));
  assert.equal(run.edited, null);
  assert.deepEqual([...new Set(asked)], [null]);
  assert.equal(toNumber(run.T), 0.501);
});

test("a rebuild input's text is a string and its edit a whole number, or left out", () => {
  const { composed, options, built } = scene("tick");
  const run = createRun(composed, options);
  const record = built(10);
  assert.throws(() => run.inputNow({ kind: "rebuild", part: "b", record, text: 5 }), /text/);
  assert.throws(() => run.inputNow({ kind: "rebuild", part: "b", record, text: "a", edit: "x" }), /edit/);
  assert.equal(run.log.inputs.length, 0);
  run.inputNow({ kind: "rebuild", part: "b", record, text: "a" });
  assert.deepEqual(run.edited, { text: "a" });
});

/** A seeded number in [0, 1). */
const seeded = (seed) => () => (seed = (seed * 48271) % 2147483647) / 2147483647;

/** A walk of plays, text edits, build-time params and scrubs, replayed after every call. */
function walk(seed, clock) {
  const rnd = seeded(seed);
  const { composed, options, edit, level } = scene(clock);
  const run = createRun(composed, options);
  const said = [];
  let n = 0;
  const ops = {
    until: () => run.runUntil(run.seconds + rnd() * (clock === "none" ? 0.004 : 0.6)),
    step: () => run.step(),
    edit: () => assert.deepEqual(run.rebuildNow(edit(rnd() < 0.5 ? "a" : "b", ++n)), []),
    level: () => { run.dropLater(); run.inputNow(level(1 + Math.floor(rnd() * 9))); },
    back: () => run.rewind(run.seconds * rnd(), { keepLater: true }),
    ask: () => run.refusal(level(1 + Math.floor(rnd() * 9))),
  };
  const names = Object.keys(ops);
  const stands = () => ({ hashes: run.hashes.slice(), T: qText(run.T), edited: run.edited, sizes: sizes(run), params: run.params("b") });
  for (let i = 0; i < 30; i++) {
    const name = names[Math.floor(rnd() * names.length)];
    said.push(name);
    ops[name]();
    const r = replay(composed, options, JSON.parse(JSON.stringify(run.record())));
    assert.equal(r.ok, true, `seed ${seed} ${clock}: ${said.join(" ")}: ${JSON.stringify(r.diagnostics)}`);
    assert.deepEqual([r.run.edited, sizes(r.run)], [run.edited, sizes(run)], `seed ${seed} ${clock}: ${said.join(" ")}`);
  }
  if (run.later) run.runUntil(run.later);
  const was = stands();
  for (let i = 0; i < 4; i++) {
    run.rewind(run.seconds * rnd(), { keepLater: true });
    if (run.later) run.runUntil(run.later);
    assert.deepEqual(stands(), was, `seed ${seed} ${clock}: ${said.join(" ")}`);
  }
}

for (const clock of ["tick", "none"]) {
  test(`a seeded walk of plays, text edits and scrubs replays after every call, and scrubs back to itself (${clock})`, () => {
    for (let seed = 1; seed <= 12; seed++) walk(seed * 13 + 1, clock);
  });
}

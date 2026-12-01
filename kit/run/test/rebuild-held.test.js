// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// A state Control's last record survives a rebuild (Ben, 2026-12-01, leaf REPtl4): a rebuild that changes a part's
// key reruns init, which resets what the part derived from its Events; the page's held value (a typed word) is the
// person's intent, so the run delivers each state Control's last applied record to the rebuilt part again, at the
// rebuild's stamp, through the wire a live record takes. Replay reads the same log, so it reproduces it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { workbench, page } from "../../workbench/index.js";
import { defineUI, list } from "../../define/index.js";
import { tiny, composedFrom } from "./helpers.js";

/** A part that keeps the last word it was sent, the last number, and every press; `trace` is what each Event input gave. */
function speller(o = {}) {
  const t = tiny("spell", {
    state: { word: "str", gain: "f64", presses: "f64", words: list("str", 100), ratios: list("str", 100) }, inputs: false,
    ports: { in: { ratio: { seam: "Event<{ key: str, value: f64 }>" }, word: { seam: "Event<{ value: str }>" }, gain: { seam: "Event<{ value: f64 }>" }, go: { seam: "Event<{ index: f64, on: bool, velocity: f64 }>" }, ...(o.extra ?? {}) } },
  }, {
    clock: () => ({ tick: 1 / 4 }), events: { in: { ratio: 4, word: 4, gain: 4, go: 8, ...(o.extraMax ?? {}) } },
    init: () => ({ word: "", gain: 0, presses: 0, words: [], ratios: [] }),
    step: (s, c) => ({ word: c.inputs.word.length ? c.inputs.word.at(-1).value : s.word, gain: c.inputs.gain.length ? c.inputs.gain.at(-1).value : s.gain, presses: s.presses + c.inputs.go.filter((r) => r.on).length, words: [...s.words, ...c.inputs.word.map((r) => r.value)], ratios: [...s.ratios, ...c.inputs.ratio.map((r) => `${r.key}=${r.value}`)] }),
  });
  defineUI(t.grammar, { controls: { word: { kind: "text" }, gain: { kind: "number", min: 0, max: 10, value: 1 }, go: { kind: "triggers", count: 2 }, ratio: { kind: "number", min: 0, max: 16, value: 1, each: () => [{ key: "a" }, { key: "b" }] } } });
  const p = t.grammar("sp");
  const composed = composedFrom(workbench("spell").part(p).wire(page.out.word, p.in.word).wire(page.out.gain, p.in.gain).wire(page.out.go, p.in.go).wire(page.out.ratio, p.in.ratio).show("state"));
  /** @param {number} n  a record that differs from the first in its key */
  const sized = (n) => t.grammar("sp").size(n).build();
  return { composed, runtimes: [t.runtime], sized, t };
}
const word = (value, T) => ({ kind: "control", T, part: "page", name: "word", value: { value } });
const gain = (value, T) => ({ kind: "control", T, part: "page", name: "gain", value: { value } });
const press = (T) => ({ kind: "control", T, part: "page", name: "go", value: { index: 0, on: true, velocity: 1 } });
const rebuildAt = (s, T, n) => ({ kind: "rebuild", T, part: "sp", record: s.sized(n), trigger: { kind: "glue", call: "sp.size" } });

test("a typed word survives a rebuild that reruns init, and a replay of the record matches", () => {
  const s = speller();
  const run = createRun(s.composed, { runtimes: s.runtimes, inputs: [word("hello", 0.1), rebuildAt(s, 0.6, 3)] });
  run.runUntil(1.2);
  assert.deepEqual(run.diagnostics, []);
  assert.equal(run.builds.length, 1);
  assert.deepEqual(run.builds[0].revision, { before: 1, after: 2 });
  assert.equal(run.state("sp").word, "hello", "the word is the person's intent, not state init derives");
  // init ran again: the history the part derived before the rebuild is gone, and the word came once, after it
  assert.deepEqual(run.state("sp").words, ["hello"]);
  const r = replay(s.composed, { runtimes: s.runtimes }, JSON.parse(JSON.stringify(run.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
});

test("each state Control's last record comes back, the latest of several; a press (a delta) does not", () => {
  const s = speller();
  const run = createRun(s.composed, { runtimes: s.runtimes, inputs: [word("a", 0.05), word("abc", 0.1), gain(7, 0.12), press(0.15), rebuildAt(s, 0.6, 3)] });
  run.runUntil(1.2);
  assert.equal(run.state("sp").word, "abc");
  assert.equal(run.state("sp").gain, 7);
  assert.equal(run.state("sp").presses, 0, "a press is a trigger, not a held value: it is not pressed again");
});

test("a rebuild that does not change the key reruns no init and delivers nothing again", () => {
  const s = speller();
  const run = createRun(s.composed, { runtimes: s.runtimes, inputs: [word("hello", 0.1), { kind: "rebuild", T: 0.6, part: "sp", record: structuredClone(s.composed.parts.find((p) => p.name === "sp").record) }] });
  run.runUntil(1.2);
  assert.deepEqual(run.state("sp").words, ["hello"]);
});

test("a Control that has not been touched delivers nothing at a rebuild", () => {
  const s = speller();
  const run = createRun(s.composed, { runtimes: s.runtimes, inputs: [rebuildAt(s, 0.6, 3)] });
  run.runUntil(1.2);
  assert.equal(run.state("sp").word, "");
  assert.deepEqual(run.state("sp").words, []);
});

test("a rewind past the rebuild and a run on gives the same state as the live run", () => {
  const s = speller();
  const run = createRun(s.composed, { runtimes: s.runtimes, inputs: [word("hello", 0.1), rebuildAt(s, 0.6, 3), word("again", 0.9)] });
  run.runUntil(1.2);
  const live = JSON.stringify(run.state("sp"));
  run.rewind(0.3, { keepLater: true });
  run.runUntil(1.2);
  assert.equal(JSON.stringify(run.state("sp")), live);
});

test("a keyed Control's last record per key comes back, each key once", () => {
  const s = speller();
  const ratio = (key, value, T) => ({ kind: "control", T, part: "page", name: "sp.ratio", value: { key, value } });
  const run = createRun(s.composed, { runtimes: s.runtimes, inputs: [ratio("a", 2, 0.05), ratio("b", 3, 0.06), ratio("a", 4, 0.1), rebuildAt(s, 0.6, 3)] });
  run.runUntil(1.2);
  assert.deepEqual(run.diagnostics, []);
  assert.deepEqual([...run.state("sp").ratios].sort(), ["a=4", "b=3"]);
});

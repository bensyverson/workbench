// The hit capability's pieces without a browser: the scene that writes the fixtures' Bench, the point sets, the readers of `wb run`'s
// answers, the comparison and its verdict, and the page script. One test runs the real `wb run` on a tiny scene (skipped where no
// `wb` is built). The real thing, in WebKit and Brave, is prerelease/hit.prerelease.js.
import assert from "node:assert/strict";
import { test } from "node:test";
import vm from "node:vm";
import { findWb } from "../../text/bound.js";
import { AIM_PX, compare, describeRow, verdict } from "../compare.js";
import { FIXTURES } from "../fixtures.js";
import { coreAnswers, keyOf, parseRun, readAnswer, script, writeProgram } from "../headless.js";
import { instrument, parseSeen } from "../page.js";
import { FIRST, MARGIN, STEP, axes, coreQueries, grid, samplePoints } from "../points.js";
import { BOX, MAX_CONTROLS, Scene, program } from "../scene.js";
import { KNOWN } from "../known.js";

/** @param {number} x @param {number} y */
const pt = (x, y) => ({ x, y });

test("a scene numbers its controls in the order they are written, a group after what it holds, and titles each", () => {
  const s = new Scene();
  const a = s.rect("a", 1, 2, 3, 4);
  const inner = s.rect("inner", 0, 0, 5, 5);
  const group = s.g("group", [".translate(x: 1.0, y: 2.0)"], [inner]);
  const plain = s.plate(0, 0, 9, 9);
  assert.deepEqual(s.controls, ["a", "inner", "group"]);
  assert.match(a, /title: "e0", on: send\(pick, Pick\(id: 0\)\)/);
  assert.match(inner, /title: "e1"/);
  assert.match(group, /^el\(\.g, \.\(transform: \[\.translate\(x: 1\.0, y: 2\.0\)\], title: "e2", on: send\(pick, Pick\(id: 2\)\)\), \[el\(\.rect/);
  assert.doesNotMatch(plain, /title|on:/, "a plain shape takes no gesture");
});

test("an ellipse is written as VIEWS.md gives it: rx and ry, placed by a translate, never cx or cy", () => {
  const e = new Scene().ellipse("e", 290, 90, 80, 40);
  assert.match(e, /translate\(x: 290\.0, y: 90\.0\)/);
  assert.match(e, /\.ellipse, \.\(rx: 80\.0, ry: 40\.0, title: "e0"/);
  assert.doesNotMatch(e, /cx|cy/);
});

test("a scene holds at most MAX_CONTROLS controls", () => {
  const s = new Scene();
  for (let i = 0; i < MAX_CONTROLS; i++) s.rect(`r${i}`, 0, 0, 1, 1);
  assert.throws(() => s.rect("one more", 0, 0, 1, 1), /at most 99 controls/);
});

test("the Program draws the board in a box of the fixed size and says what the last press reached", () => {
  const text = program(["el(.rect, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0), [])"]);
  assert.match(text, new RegExp(`width: ${BOX.width}\\.0, height: ${BOX.height}\\.0`));
  assert.match(text, /control pick = \.record/);
  assert.match(text, /text\("n=\{st\.n\} last=\{st\.last\}"\)/);
  assert.doesNotMatch(text, /title: "root"/, "the svg itself listens to nothing: a press nothing takes is refused, and that is the answer none");
});

test("the fixtures: the eight of the brief and the round one, each with distinct controls, each name once", () => {
  assert.deepEqual(
    FIXTURES.map((f) => f.name),
    ["panels", "overlap", "translate", "scale", "quarter-turn", "covers", "chart", "round", "stack"],
  );
  for (const f of FIXTURES) {
    assert.ok(f.why.length > 20, `${f.name} says what it is for`);
    const s = new Scene();
    const labels = f.stack ? f.stack.labels : (f.scene?.(s), s.controls);
    assert.ok(labels.length >= 4, `${f.name} has controls`);
    assert.equal(new Set(labels).size, labels.length, `${f.name}: each control is described once (a known record is keyed by the description)`);
    for (const r of f.refuses ?? []) assert.ok(labels.includes(r), `${f.name} refuses "${r}", which is no control`);
    for (const key of KNOWN.get(f.name)?.keys() ?? []) {
      const [from, to] = key.split(" -> ");
      for (const side of [from, to]) assert.ok(side === "none" || labels.includes(side), `${f.name}: the record "${key}" names "${side}", which is no control`);
    }
  }
  for (const name of KNOWN.keys()) assert.ok(FIXTURES.some((f) => f.name === name), `known.js names fixture ${name}`);
});

test("the grid is off round numbers and inside the box; the samples are unique, ordered and keep the controls' own points with rings", () => {
  const g = grid();
  assert.ok(g.length > 400);
  assert.ok(g.every((p) => p.x >= 0 && p.x < BOX.width && p.y >= 0 && p.y < BOX.height));
  assert.ok(STEP % 10 !== 0 && STEP % 5 !== 0 && FIRST % 10 !== 0, "the step and the first point are not round: a round grid sits on the edges of round shapes");
  assert.ok(g.filter((p) => p.x % 10 === 0).length < g.length / 8, "few samples fall on a multiple of ten");
  const samples = samplePoints([pt(300, 150), pt(300, 150), pt(-5, 3)]);
  const keys = samples.map(keyOf);
  assert.equal(new Set(keys).size, keys.length);
  for (const k of ["300,150", "309,150", "300,141", "305,155", "291,141"]) assert.ok(keys.includes(k), `${k} is a sample`);
  assert.ok(samples.every((p) => p.x >= 0 && p.y >= 0), "a ring point outside the box is dropped");
  for (let i = 1; i < samples.length; i++) assert.ok(samples[i - 1].y < samples[i].y || (samples[i - 1].y === samples[i].y && samples[i - 1].x < samples[i].x));
});

test("the core is asked at each sample and at the points one margin away along each axis, once each", () => {
  const q = coreQueries([pt(10, 10), pt(11, 10)]).map(keyOf);
  assert.deepEqual(new Set(q), new Set(["10,10", "11,10", "9,10", "10,11", "10,9", "12,10", "11,11", "11,9"]));
  assert.equal(q.length, 8);
  assert.deepEqual(axes(pt(5, 5), MARGIN).map(keyOf), ["6,5", "4,5", "5,6", "5,4"]);
});

test("the script presses at the view's own units and reads the readout after each press", () => {
  assert.equal(script("board", "readout", [pt(7, 26)], 1), 'press view="board" at=7,26\nprint pane=readout\n');
  assert.equal(script("a.floor + a.top", "a.readout", [pt(127, 26)], 10), 'press view="a.floor + a.top" at=12.7,2.6\nprint pane=a.readout\n');
});

test("a readout is read against the count before it: a press that changed nothing reached nothing", () => {
  assert.deepEqual(readAnswer("<div>n=3 last=7</div>", 2), { n: 3, answer: "e7" });
  assert.deepEqual(readAnswer("<div>n=3 last=7</div>", 3), { n: 3, answer: "none" });
  assert.throws(() => readAnswer("<div>n=5 last=7</div>", 3), /heard 2 times/);
  assert.throws(() => readAnswer("<div>nothing</div>", 0), /not "n=<count> last=<id>"/);
});

/** @param {object} o @returns {string} */
const line = (o) => JSON.stringify(o);

test("a run's answers: names split into points and refusals, a press heard reads its readout, a refused press is none and ends the script", () => {
  const out = [
    line({ command: "names", line: null, status: "ok", rows: [
      { kind: "name", of: "element", about: 'at 60,40 label "e0"', line: "press el=board/0" },
      { kind: "name", of: "element", about: 'label "e1"', line: "press el=board/1" },
      { kind: "name", of: "pane", about: "", line: "show pane=board" },
    ] }),
    line({ command: "press view=board at=60,40", status: "ok", rows: [] }),
    line({ command: "print pane=readout", status: "ok", rows: [{ kind: "view", line: "<div>n=1 last=0</div>" }] }),
    line({ command: "press view=board at=5,5", status: "error", error: { code: "WB030", message: "nothing listens" }, rows: [] }),
    line({ command: "print pane=readout", status: "ok", rows: [{ kind: "view", line: "<div>n=1 last=0</div>" }] }),
    line({ command: "press view=board at=9,9", status: "cascaded", rows: [] }),
    line({ cascaded: 1, failed: 1, ok: 3 }),
  ].join("\n");
  const got = parseRun(out, 3);
  assert.deepEqual(got.answers, ["e0", "none"], "the third point did not run: the caller starts again after the second");
  assert.deepEqual(got.names.landed, [{ id: "e0", at: { x: 60, y: 40 }, label: "e0" }]);
  assert.deepEqual(got.names.refused.map((r) => r.id), ["e1"]);
  assert.throws(() => parseRun(out.replace("WB030", "WB022"), 3), /was error/);
});

test("a fixture's answers: stable points only; the core's aim, a refused element and a known record are named, the rest is real", () => {
  const what = (/** @type {string} */ a) => ({ e0: "button", e1: "dot", e2: "bar" })[a] ?? a;
  const at = (/** @type {number} */ x, /** @type {number} */ y) => pt(x, y);
  const samples = [at(100, 100), at(101, 100), at(40, 50), at(60, 50), at(70, 50), at(80, 50), at(90, 50)];
  /** @type {Map<string, string>} */
  const core = new Map();
  // 100,100 and 101,100 are steady (the button) with the points one px around them
  for (const p of [at(100, 100), at(99, 100), at(100, 101), at(100, 99), at(101, 100), at(102, 100), at(101, 101), at(101, 99)]) core.set(keyOf(p), "e0");
  // 40,50 and 60,50: the core presses the dot, the browser reaches nothing; 70,50: a known pair; 80,50: the browser reaches the refused bar; 90,50 is an edge
  for (const [p, a] of /** @type {const} */ ([[at(40, 50), "e1"], [at(60, 50), "e1"], [at(70, 50), "e2"], [at(80, 50), "none"], [at(90, 50), "e0"]])) {
    for (const q of [p, ...axes(p, MARGIN)]) core.set(keyOf(q), a);
  }
  core.set(keyOf(at(91, 50)), "none");
  /** @type {Record<string, string>} */
  const browser = { "100,100": "e0", "101,100": "e0", "40,50": "none", "60,50": "none", "70,50": "none", "80,50": "e2", "90,50": "e0" };
  const landed = [{ id: "e1", at: at(30, 50) }];
  const r = compare({ samples, core, browser, landed, refused: new Set(["e2"]), known: new Set(["bar -> none"]), what });
  assert.equal(r.samples, 7);
  assert.equal(r.unstable, 1, "90,50: the core's answer at 91,50 is another");
  assert.equal(r.compared, 5);
  assert.equal(r.agree, 2);
  assert.deepEqual(r.aim.map((x) => keyOf(x.point)), ["40,50"], "10 px from the dot's point: within the aim's 12");
  assert.deepEqual(r.refused.map((x) => keyOf(x.point)), ["80,50"], "the browser reached the refused bar: listed, not compared");
  assert.deepEqual([...r.known.keys()], ["bar -> none"]);
  assert.deepEqual(r.real.map((x) => keyOf(x.point)), ["60,50"], "30 px from the dot's point: beyond the aim, so a real disagreement");
  assert.match(describeRow(r.real[0], what), /^\(60,50\): core presses e1 \[dot\], browser reaches none$/);
  assert.equal(AIM_PX, 12);
});

test("the verdict fails on a real disagreement, on a stale record, and counts a record as real when strict", () => {
  const what = (/** @type {string} */ a) => a;
  /** @type {import("../compare.js").Result} */
  const clean = { samples: 3, unstable: 0, compared: 3, agree: 1, aim: [], refused: [], known: new Map([["a -> none", [{ point: pt(1, 1), core: "a", browser: "none" }]]]), real: [] };
  assert.deepEqual(verdict(clean, new Map([["a -> none", "why"]]), what), []);
  const stale = verdict({ ...clean, known: new Map() }, new Map([["a -> none", "why"]]), what);
  assert.equal(stale.length, 1);
  assert.match(stale[0], /known record "a -> none" matched no point: the disagreement is gone/);
  const real = verdict({ ...clean, real: [{ point: pt(2, 2), core: "b", browser: "outside:div.plant" }] }, new Map([["a -> none", "why"]]), what);
  assert.match(real[0], /1 of 3 compared points reach another control in the browser[^]*\(2,2\): core presses b, browser reaches outside:div\.plant/);
  const strict = verdict(clean, new Map([["a -> none", "why"]]), what, { strict: true });
  assert.match(strict[0], /1 of 3 compared points/, "strict ignores the records");
  assert.equal(strict.length, 1, "and a record is not stale when strict");
});

test("the page script is one JS function with the points in it, and the page keeps the bundled page's own script", () => {
  const html = instrument("<html><head></head><body><div id=app></div></body></html>", { pane: "board", unit: 1, points: [pt(7, 7)], deadlineMs: 1000, quietMs: 10, plant: false, rootSelector: "svg" });
  assert.match(html, /<div id=app><\/div><pre id="result">probing<\/pre><script>\(async function tail/);
  const script = /<script>([^]*)<\/script>/.exec(html)?.[1] ?? "";
  assert.doesNotThrow(() => new vm.Script(script), "the script parses");
  assert.match(script, /elementFromPoint/);
  assert.match(script, /"points":\[\{"x":7,"y":7\}\]/);
  assert.deepEqual(parseSeen('{"found":true,"answers":{"7,7":"e0"}}').answers, { "7,7": "e0" });
});

const wb = findWb();

test("wb run on a tiny scene: a press inside a control reaches it, a press nothing takes is none, the aim reaches a small control", { skip: wb ? false : "no wb binary: build one (cargo build --release -p wb-cli) or set WB_BIN" }, async () => {
  const s = new Scene();
  const body = [s.rect("big", 100, 100, 50, 50), s.rect("dot", 300, 200, 6, 6), s.plate(100, 100, 20, 20)];
  const { file, dispose } = writeProgram("hit-test", program(body));
  try {
    const points = [pt(130, 130), pt(110, 110), pt(10, 10), pt(303, 203), pt(310, 203), pt(330, 203), pt(120, 130)];
    const { names, answers } = await coreAnswers(/** @type {string} */ (wb), { file, pane: "board", readout: "readout", unit: 1 }, points);
    assert.ok(names.landed.some((l) => l.id === "e1" && l.at.x === 303 && l.at.y === 203), "the dot's point is its center");
    assert.equal(answers.get("130,130"), "e0");
    assert.equal(answers.get("110,110"), "none", "a plain shape over the control covers it: nothing listens there");
    assert.equal(answers.get("10,10"), "none");
    assert.equal(answers.get("303,203"), "e1");
    assert.equal(answers.get("310,203"), "e1", "7 px from the dot's point: its shape ends at 306, the aim reaches it");
    assert.equal(answers.get("330,203"), "none", "27 px away: beyond the aim");
    assert.equal(answers.get("120,130"), "e0", "the cover's edge: the control shows to its right");
  } finally {
    dispose();
  }
});

// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The review of the second cut of the view-is-the-web deletion (commit 932a60a, leaf 62chBm): probes of what the cut
// must not have changed in a run, on compositions that never held a picture. The first two are a finding's red
// probe: the cut took `redraw` out of `run.rewind`, which was also what set a part's Kernel globals back to the ones
// its restored state was committed under. The rest hold kept behavior whose tests went with the picture tests, or
// that no test held. The parts are a mixing desk, a piano roll with its transport and ruler, and a router with two
// instruments; none is a founding example.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay, RunError } from "../index.js";
import { workbench, page } from "../../workbench/index.js";
import { defineDialect, defineGrammar, defineRuntime, exact, list, vector, name, data, lambda } from "../../define/index.js";
import { tiny, ticker, controlsOf, composedFrom } from "./helpers.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const marks = (run) => run.hashes.map((h) => `${h.T} ${h.hash}`);

function refusal(f) {
  try { f(); } catch (e) { if (e instanceof RunError) return e; throw e; }
  throw new Error("nothing was refused");
}

/**
 * Runs `inputs` to `until`, then for each `t` runs a fresh run to `until`, rewinds it to `t`, logs the inputs the
 * rewind dropped, runs on, and compares every instant's hash with the straight run's.
 */
function rewindsAgree(composed, options, inputs, until, times) {
  const fresh = () => createRun(composed, { ...options, checkpointEvery: 0.25, inputs });
  const straight = fresh().runUntil(until);
  for (const t of times) {
    const run = fresh().runUntil(until);
    run.rewind(t);
    for (const e of inputs) if (e.T > t) run.input(e);
    run.runUntil(until);
    assert.deepEqual(marks(run), marks(straight), `rewound to ${t}`);
    assert.deepEqual(run.diagnostics, straight.diagnostics, `rewound to ${t}: the notes`);
    assert.deepEqual(run.builds, straight.builds, `rewound to ${t}: the build events`);
  }
  assert.equal(replay(composed, { runtimes: options.runtimes, packages: options.packages }, JSON.parse(JSON.stringify(straight.record()))).ok, true);
  return straight;
}

/**
 * A Dialect whose Library function reads a global, called by a Runtime Lambda and by a value output's lambda.
 * `tiny` (helpers.js) declares no Library, so this one is written out.
 */
function withLibrary(n, d, rt) {
  for (const side of ["out", "in"]) for (const p of Object.values(d.ports[side] ?? {})) p.note ??= "n";
  const dialect = defineDialect({
    name: n, numberType: "f64", text: () => "",
    types: { v2: vector(2, "f64") },
    spaces: { s: { pure: true } },
    objects: { In: { label: "the inputs (inp)", members: {} }, Params: { label: "the params ($)", members: {} }, ...(d.objects ?? {}) },
    globals: { inp: "In", $: "Params", ...(d.globals ?? {}) },
    targets: { js: { accepts: "*", compare: exact() } },
    slots: { k: { params: [], returns: "f64", space: "s" } },
    params: { object: "Params", name: "$" },
    ...(d.library ? { library: d.library } : {}),
    environment(program) { return { objects: { Params: { members: Object.fromEntries(Object.keys(program.params ?? {}).map((p) => [p, "f64"])) } } }; },
    state: d.state,
    frames: { px: { dims: 2, note: "pixels" } },
    ports: d.ports,
    inputs: { object: "In", name: "inp" },
  });
  const grammar = defineGrammar(dialect, { root: n, params: { slot: "param" }, constructs: { [n]: { opens: [name()], slots: { param: PARAM, k: { kind: "decl", args: [lambda("k")] } } } } });
  return { grammar, runtime: defineRuntime(grammar, rt) };
}

/**
 * A mixing desk: the mixer's output `level` is its state's x through the Library's `boost`, which reads a global (the
 * params' `gain`, or the value input `drive` an oscillator feeds). A meter reads `level` across a delayed wire and
 * steps first, so each instant it reads the mixer's output before the mixer has stepped.
 * @param {"param" | "input"} reads
 */
function desk(reads) {
  const mixer = withLibrary("mixer", {
    state: { x: "f64" },
    library: { boost: { fn: reads === "param" ? "(x) => x * $.gain" : "(x) => x * inp.drive" } },
    ports: { in: reads === "param" ? {} : { drive: { seam: "f64", default: 1 } }, out: { level: { seam: "f64", from: (s, $) => boost(s.x) } } },
  }, { clock: () => ({ tick: 1 / 4 }), init: () => ({ x: 1 }), step: (s, c) => ({ x: s.x + Object.values(c.kernels)[0]() * 0 + 1 }) });
  const meter = withLibrary("meter", { state: { seen: list("f64", 1000) }, ports: { in: { level: { seam: "f64", default: 0 } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ seen: [] }), step: (s, c) => ({ seen: [...s.seen, c.inputs.level] }) });
  const osc = withLibrary("osc", { state: { v: "f64" }, ports: { out: { v: { seam: "f64", from: "v" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ v: 1 }), step: (s) => ({ v: s.v * 2 }) });
  const mix = mixer.grammar("mix").param("gain", { value: 1, min: 0, max: 100 }).k("() => boost(1)");
  const vu = meter.grammar("vu");
  const runtimes = [mixer.runtime, meter.runtime, osc.runtime];
  let c = workbench("desk").part(vu).part(mix);
  if (reads === "input") { const lfo = osc.grammar("lfo"); c = c.part(lfo).wire(lfo.out.v, mix.in.drive); }
  const composed = composedFrom(c.wire(mix.out.level, vu.in.level, { delay: true }).show("state"));
  const inputs = reads === "param" ? [{ kind: "param", T: 0.3, part: "mix", name: "gain", value: 2 }, { kind: "param", T: 0.8, part: "mix", name: "gain", value: 5 }] : [];
  return { composed, runtimes, inputs };
}

// FINDING 1 (to file; red on 932a60a, green on its parent 5e13053). A Kernel reads `$` and the inputs global through
// `compiled.globals.current`, which only runInit and runStep set (part.js, globalsFor). A value output's lambda gets
// the state and the params as arguments, but a Library function it calls reads the globals: those of the part's last
// step to run. Until the cut, `run.rewind` called `redraw` on every part, which set the globals back to the value
// inputs and params the restored state was committed under (`drawValues`, `drawParams`) before it built the lists.
// The cut removed `redraw` and `drawValues` whole, so after a rewind the globals are still those of the last step of
// the branch the rewind abandoned, until the part steps again. Whatever reads the output before that reads the
// abandoned future: `run.output`, a param wire, and a consumer that steps before the producer (a delayed wire).
for (const reads of ["param", "input"]) {
  test(`a value output whose lambda calls a Library function that reads ${reads === "param" ? "the params" : "a value input"} reads after a rewind what the straight run read there, and the rerun matches`, () => {
    const { composed, runtimes, inputs } = desk(reads);
    const fresh = () => createRun(composed, { runtimes, checkpointEvery: 0.25, inputs });
    const straight = fresh().runUntil(1.5);
    for (const t of [0, 0.25, 0.4, 0.5, 0.9, 1]) {
      const run = fresh().runUntil(1.5);
      run.rewind(t);
      assert.equal(run.output("mix", "level"), fresh().runUntil(t).output("mix", "level"), `rewound to ${t}: run.output reads what a run that stops there reads`);
      for (const e of inputs) if (e.T > t) run.input(e);
      run.runUntil(1.5);
      assert.deepEqual(run.state("vu").seen, straight.state("vu").seen, `rewound to ${t}: what the meter read`);
      assert.deepEqual(marks(run), marks(straight), `rewound to ${t}`);
    }
  });
}

test("beside finding 1: the same desk's straight run reads its output through the Library function, and replays", () => {
  for (const reads of ["param", "input"]) {
    const { composed, runtimes, inputs } = desk(reads);
    const run = createRun(composed, { runtimes, inputs }).runUntil(1.5);
    assert.deepEqual(run.diagnostics, []);
    assert.deepEqual(run.state("vu").seen, reads === "param" ? [1, 2, 3, 8, 10, 30, 35] : [1, 4, 12, 32, 80, 192, 448]);
    assert.equal(replay(composed, { runtimes }, JSON.parse(JSON.stringify(run.record()))).ok, true);
  }
});

// FINDING 3 (the integrator's decision: the parent's behavior, 5e13053). runInit and runStep ended with a second
// globalsFor call, which replaced the globals object and dropped what the runtime set on ctx.globals. A Library
// function that reads such a global then threw a TypeError naming it, when a value output was read after the init or
// the step: the global is a function of the step, not of the committed state, so it does not outlive the step.
test("a global the runtime sets on ctx.globals in its init or step does not outlive it: a value output whose Library function reads it throws a TypeError naming the global, as before the cut", () => {
  const gauge = withLibrary("gauge", {
    state: { x: "f64" },
    objects: { Tune: { label: "what the runtime sets in a step", members: { v: "f64" } } },
    globals: { tuning: "Tune" },
    library: { tuned: { fn: "(x) => x + tuning.v" } },
    ports: { in: {}, out: { level: { seam: "f64", from: (s) => tuned(s.x) } } },
  }, { clock: () => ({ tick: 1 / 4 }), init: (r, c) => { c.globals.tuning = { v: 100 }; return { x: 1 }; }, step: (s, c) => { c.globals.tuning = { v: 1000 + s.x }; return { x: s.x + 1 }; } });
  const g = gauge.grammar("g").k("() => tuned(1)");
  const composed = composedFrom(workbench("gauge").part(g).show("state"));
  const run = createRun(composed, { runtimes: [gauge.runtime] });
  assert.throws(() => run.output("g", "level"), /the global 'tuning' has no value in this step/, "after init");
  run.runUntil(0.5);
  assert.throws(() => run.output("g", "level"), /the global 'tuning' has no value in this step/, "after a step");
});

for (const reads of ["param", "input"]) {
  test(`a rewind to each of several instants, including the gap after a param input with no step, then a rerun, matches the straight run: a value output reading ${reads === "param" ? "a param" : "a value input"} through a Library function`, () => {
    const { composed, runtimes, inputs } = desk(reads);
    const fresh = () => createRun(composed, { runtimes, checkpointEvery: 0.25, inputs });
    const straight = fresh().runUntil(1.5);
    // 0.3 and 0.8 are the param inputs' stamps; 0.35 and 0.85 sit in the gap after each, before the next step
    for (const t of [0, 0.1, 0.25, 0.3, 0.35, 0.5, 0.8, 0.85, 1, 1.25]) {
      const run = fresh().runUntil(1.5);
      run.rewind(t);
      assert.equal(run.output("mix", "level"), fresh().runUntil(t).output("mix", "level"), `rewound to ${t}: the output right after`);
      for (const e of inputs) if (e.T > t) run.input(e);
      run.runUntil(1.5);
      assert.deepEqual(run.state("vu").seen, straight.state("vu").seen, `rewound to ${t}: what the meter read`);
      assert.deepEqual(marks(run), marks(straight), `rewound to ${t}: the hashes`);
      assert.deepEqual(run.diagnostics, straight.diagnostics, `rewound to ${t}: the notes`);
    }
  });
}

/**
 * A piano roll: a transport ticks a playhead along a frame of beats whose extent is the pattern's length; the roll, a
 * demand part, takes the playhead as a point in its pixels across an anchored edge and has a run-time param `zoom`;
 * a ruler, a demand part with no input, has a run-time param `div`.
 */
function pianoRoll() {
  const transport = tiny("transport", { state: { beat: "f64" }, inputs: false, frames: { beat: { dims: 2, note: "beats", extent: (r) => ({ min: [0, 0], max: [r.size ?? 16, 1] }) } },
    ports: { out: { head: { seam: "point2@beat", from: (s) => [s.beat, 0] } } } },
  { clock: () => ({ tick: 1 / 4 }), init: () => ({ beat: 0 }), step: (s) => ({ beat: s.beat + 1 }) });
  const roll = tiny("roll", { state: { at: "v2", steps: "f64", zoom: "f64" }, slots: { param: PARAM }, frames: { px: { dims: 2, note: "pixels", extent: () => ({ min: [0, 0], max: [320, 96] }) } },
    ports: { in: { head: { seam: "point2@px", default: [0, 0] } } } },
  { clock: () => ({ demand: true }), init: () => ({ at: [0, 0], steps: 0, zoom: 0 }), step: (s, c) => ({ at: c.inputs.head, steps: s.steps + 1, zoom: c.params.zoom }) });
  const ruler = tiny("ruler", { state: { div: "f64", steps: "f64" }, inputs: false, slots: { param: PARAM }, ports: {} },
    { clock: () => ({ demand: true }), init: () => ({ div: 0, steps: 0 }), step: (s, c) => ({ div: c.params.div, steps: s.steps + 1 }) });
  const t = transport.grammar("clock").size(16), r = roll.grammar("keys").param("zoom", { value: 1, min: 0, max: 8 });
  const marksPart = (div) => ruler.grammar("marks").param("div", { value: div, min: 1, max: 16 });
  const runtimes = [transport.runtime, roll.runtime, ruler.runtime];
  const composed = composedFrom(workbench("piano-roll").part(t).part(r).part(marksPart(4)).edge(t.frame.beat, r.frame.px, { scale: [10, 96], anchor: "max" }).wire(t.out.head, r.in.head).show("state"));
  return { composed, runtimes, longer: transport.grammar("clock").size(24).build(), finer: marksPart(8).build() };
}

test("a piano roll: a demand part woken by a value, by a param input and by a same-key rebuild steps at the same instants after a rewind to any time, and an anchored edge moved by a rebuild stays moved", () => {
  const { composed, runtimes, longer, finer } = pianoRoll();
  const inputs = [
    { kind: "param", T: 0.3, part: "keys", name: "zoom", value: 2 },
    { kind: "rebuild", T: 0.55, part: "clock", record: longer },
    { kind: "rebuild", T: 0.8, part: "marks", record: finer },
    { kind: "param", T: 1.1, part: "marks", name: "div", value: 2 },
  ];
  const straight = rewindsAgree(composed, { runtimes }, inputs, 2, [0, 0.25, 0.3, 0.4, 0.5, 0.6, 0.75, 0.9, 1, 1.2, 1.6]);
  assert.deepEqual(straight.diagnostics.filter((d) => d.severity === "error"), []);
  // the ruler steps at 0, at 1 (the same-key rebuild at 0.8 changed div with no commit) and at 5/4 (the param input at 1.1)
  assert.deepEqual(straight.state("marks"), { div: 2, steps: 3 });
  assert.deepEqual(straight.builds.map((b) => [b.part, b.ok]), [["clock", true], ["marks", true]]);
  assert.deepEqual([straight.snapshot("clock").revision, straight.snapshot("marks").revision], [2, 1], "the transport restarted on its new key; the ruler kept its key and its state");
  // 16 beats at 10 px end on the roll's right edge: offset 320 - 160; 24 beats: 320 - 240. The transport restarted at 3/4
  assert.deepEqual(straight.builds[0].edges, [{ from: "clock.beat", to: "keys.px", before: { scale: [10, 96], offset: [160, 0] }, after: { scale: [10, 96], offset: [80, 0] } }]);
  assert.deepEqual(straight.state("keys").at, [80 + 10 * straight.state("clock").beat, 0]);
  assert.equal(straight.state("keys").zoom, 2);
});

/**
 * A router and two instruments, named with the retired words: the part `layer` (a voice with a param `layer`, and an
 * Event input `pointer` the page's Control `pointer` plays) and the part `pointer` (a drone with a param `pointer`).
 */
function routed() {
  const router = tiny("router", { state: { n: "f64" }, inputs: false, ports: { out: { note: { seam: "Event<{ n: f64 }>" }, count: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 0 }), step: (s, c) => { c.events.note.push({ n: s.n }, { n: s.n + 1 }); return { n: s.n + 2 }; }, events: { out: { note: 2 } } });
  const voice = tiny("voice", { state: { got: list("f64", 1000), played: list("f64", 100), layer: "f64" }, inputs: false, slots: { param: PARAM },
    ports: { in: { note: { seam: "Event<{ n: f64 }>" }, pointer: { seam: "Event<{ value: f64 }>" } } } },
  { clock: () => ({ tick: 1 / 2 }), init: () => ({ got: [], played: [], layer: 0 }), events: { in: { note: 8, pointer: 8 } },
    step: (s, c) => ({ got: [...s.got, ...c.inputs.note.map((x) => x.n)], played: [...s.played, ...c.inputs.pointer.map((x) => x.value)], layer: c.params.layer }) });
  const drone = tiny("drone", { state: { got: list("f64", 1000), count: "f64", pointer: "f64" }, slots: { param: PARAM },
    ports: { in: { note: { seam: "Event<{ n: f64 }>" }, count: { seam: "f64", default: 0 } } } },
  { clock: () => ({ tick: 1 / 4 }), init: () => ({ got: [], count: 0, pointer: 0 }), events: { in: { note: 1 } },
    step: (s, c) => ({ got: [...s.got, ...c.inputs.note.map((x) => x.n)], count: c.inputs.count, pointer: c.params.pointer }) });
  const mux = router.grammar("mux");
  const a = voice.grammar("layer").param("layer", { value: 1, min: 0, max: 8 });
  const b = drone.grammar("pointer").param("pointer", { value: 3, min: 0, max: 8 });
  const runtimes = [router.runtime, voice.runtime, drone.runtime];
  const packages = controlsOf(voice, { pointer: { kind: "number", min: 0, max: 9, value: 0 } });
  const composed = composedFrom(workbench("routed").part(mux).part(a).part(b)
    .wire(mux.out.note, a.in.note, { delay: true }).wire(mux.out.note, b.in.note, { overflow: "keepLast" }).wire(mux.out.count, b.in.count).wire(page.out.pointer, a.in.pointer).show("state"));
  return { composed, runtimes, packages };
}
const played = (T, value) => ({ kind: "control", T, part: "page", name: "pointer", value: { value } });

test("a router and two instruments named layer and pointer, with params and a Control of those names, compose, run, rewind and replay: only a part entry's `layer` field and an input's `pointer` kind are refused", () => {
  const { composed, runtimes, packages } = routed();
  assert.deepEqual(composed.parts.map((p) => p.name), ["page", "mux", "layer", "pointer"]);
  const inputs = [played(0.1, 4), { kind: "param", T: 0.3, part: "layer", name: "layer", value: 5 }, played(0.6, 7), { kind: "param", T: 0.7, part: "pointer", name: "pointer", value: 6 }];
  const run = rewindsAgree(composed, { runtimes, packages }, inputs, 2, [0, 0.25, 0.35, 0.5, 0.65, 1, 1.5]);
  assert.deepEqual(run.diagnostics.filter((d) => d.severity === "error"), []);
  // the delayed wire: the voice (every 1/2) takes what the router pushed before its instant; the keepLast one: the drone takes each instant's newest
  assert.deepEqual(run.state("layer").got.slice(0, 6), [0, 1, 2, 3, 4, 5]);
  assert.deepEqual(run.state("layer").played, [4, 7]);
  assert.equal(run.state("layer").layer, 5);
  assert.deepEqual(run.state("pointer").got.slice(0, 4), [1, 3, 5, 7]);
  assert.equal(run.state("pointer").pointer, 6);
  assert.equal(run.state("pointer").count, run.state("mux").n);
  assert.deepEqual(Object.keys(run.stats().overflow), ["mux.out.note → pointer.in.note"], "the policy dropped the older record of each pair");
  assert.deepEqual(Object.keys(run.snapshot("layer")), ["state", "revision", "T"]);
  assert.equal(run.output("mux", "count"), run.state("mux").n);
  // and the two refusals stand beside them, on this record
  const e = refusal(() => createRun({ ...composed, parts: [...composed.parts, { name: "both", dialect: "voice", record: composed.parts[2].record, layer: undefined }] }, { runtimes, packages }));
  assert.deepEqual(e.diagnostics.map((d) => d.code), ["N007"], "an entry that carries the field is refused, whatever it holds");
  const fresh = createRun(composed, { runtimes, packages });
  assert.deepEqual(refusal(() => fresh.input({ kind: "pointer", T: 0.1, part: "layer", value: { value: 1 } })).diagnostics.map((d) => d.code), ["N013"]);
  assert.equal(fresh.refusal(played(0.1, 4)), null);
});

test("a Dialect named layer is a stepping part: only a part entry's `layer` field is refused (the test of this went with the stacking part's)", () => {
  const t = tiny("layer", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } }, { clock: () => ({ tick: 1 / 4 }), init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
  const composed = composedFrom(workbench("named").part(t.grammar("pointer")).show("state"));
  assert.equal(composed.parts[0].dialect, "layer");
  const run = createRun(composed, { runtimes: [t.runtime] }).runUntil(1);
  assert.equal(run.state("pointer").k, 5);
});

test("a record an earlier kit composed, still carrying `view`, `profile` and a part's `pointer`, runs as the same record without them: no field of a picture is read, and none throws", () => {
  const { composed, runtimes, packages } = routed();
  const inputs = [played(0.1, 4), played(0.6, 7)];
  const old = { ...composed, view: "view", profile: { name: "canvas", ops: ["rect"] }, parts: composed.parts.map((p) => (p.name === "layer" ? { ...p, pointer: { view: "pointer" }, draws: { view: [] } } : p)) };
  const a = createRun(composed, { runtimes, packages, inputs }).runUntil(2), b = createRun(old, { runtimes, packages, inputs }).runUntil(2);
  assert.deepEqual(marks(b), marks(a));
  assert.equal(b.compositionKey, a.compositionKey);
  assert.equal(replay(old, { runtimes, packages }, JSON.parse(JSON.stringify(a.record()))).ok, true);
});

test("a log recorded earlier that holds an input of the retired kind does not replay: the replay is refused by code (N013), not by a TypeError, wherever the input stands in the log", () => {
  const { composed, runtimes, packages } = routed();
  const run = createRun(composed, { runtimes, packages, inputs: [played(0.1, 4)] }).runUntil(1);
  const record = JSON.parse(JSON.stringify(run.record()));
  for (const at of [0, 1]) {
    const log = { ...record, log: { ...record.log, inputs: [...record.log.inputs] } };
    log.log.inputs.splice(at, 0, { kind: "pointer", T: "1/20", part: "layer", output: "view", name: "pointer", value: { phase: "down", at: [1, 1] } });
    const e = refusal(() => replay(composed, { runtimes, packages }, log));
    assert.deepEqual(e.diagnostics.map((d) => d.code), ["N013"]);
    assert.match(e.message, /kind: "control", part: "page"/);
  }
  // an input that is no input at all is still a plain Error, not a code
  assert.throws(() => run.input({ kind: "pointers", T: 1.5, part: "layer" }), (x) => !(x instanceof RunError) && /an input is \{ kind, T, … \}/.test(x.message));
  assert.throws(() => run.input(null), (x) => !(x instanceof RunError));
});

test("a demand part beside a ticking one is passed over at every tick that changes nothing for it: no value, no Event, no param, no rebuild", () => {
  const idle = tiny("idle", { state: { steps: "f64", seen: "f64" }, slots: { param: PARAM }, ports: { in: { level: { seam: "f64", default: 0 } } } },
    { clock: () => ({ demand: true }), init: () => ({ steps: 0, seen: 0 }), step: (s, c) => ({ steps: s.steps + 1, seen: c.inputs.level + c.params.trim }) });
  const src = tiny("src", { state: { v: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "v" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ v: 0 }), step: (s, c) => ({ v: c.T >= 1 ? 9 : 0 }) });
  const beat = ticker("beat", { tick: 1 / 8 });
  const a = src.grammar("a"), b = idle.grammar("b").param("trim", { value: 1, min: 0, max: 8 });
  const runtimes = [idle.runtime, src.runtime, beat.runtime];
  const composed = composedFrom(workbench("idle").part(a).part(b).part(beat.part).wire(a.out.v, b.in.level).show("state"));
  // a param input that sets the value the param already holds changes nothing, and wakes nothing
  const inputs = [{ kind: "param", T: 0.3, part: "b", name: "trim", value: 1 }, { kind: "param", T: 1.6, part: "b", name: "trim", value: 2 }];
  const run = rewindsAgree(composed, { runtimes }, inputs, 2, [0, 0.3, 0.45, 1, 1.1, 1.7]);
  const woke = run.hashes.filter((h, i) => i === 0 || h.parts.b !== run.hashes[i - 1].parts.b).map((h) => h.T);
  assert.deepEqual(woke, ["0", "1", "13/8"], "at 0, when the value changed, and at the first instant after the param changed");
  assert.deepEqual(run.state("b"), { steps: 3, seen: 11 });
});

// FINDING 2 (a test lost, restored here). The one test that failed when a delayed value wire read its producer's
// state now, not as the instant began, was draw-restore.test.js's "a delayed wire reads the lists as its instant
// began", which the cut deleted with the picture tests (mutation: viewOf in scheduler.js returning the live view for
// a delayed wire; 1 failing test on the parent, 0 on 932a60a). The producer is added first, so it steps first.
test("a delayed value wire reads its producer's state as the instant began, though the producer stepped first; the undelayed wire beside it reads the state now", () => {
  const src = tiny("counter", { state: { v: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "v" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ v: 0 }), step: (s) => ({ v: s.v + 1 }) });
  const tap = tiny("tap", { state: { was: list("f64", 100), now: list("f64", 100) }, ports: { in: { was: { seam: "f64", default: -1 }, now: { seam: "f64", default: -1 } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ was: [], now: [] }), step: (s, c) => ({ was: [...s.was, c.inputs.was], now: [...s.now, c.inputs.now] }) });
  const a = src.grammar("count"), b = tap.grammar("scope");
  const runtimes = [src.runtime, tap.runtime];
  const composed = composedFrom(workbench("scope").part(a).part(b).wire(a.out.v, b.in.was, { delay: true }).wire(a.out.v, b.in.now).show("state"));
  const run = rewindsAgree(composed, { runtimes }, [], 1, [0, 0.25, 0.6]);
  assert.deepEqual(run.state("scope"), { was: [0, 1, 2, 3, 4], now: [1, 2, 3, 4, 5] });
});

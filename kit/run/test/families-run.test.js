// Running port families (draft-api part 3, "In a runtime"): events and inputs by member, a queue per member, the
// kit's fill of a `to` member's record, and a declared output on a wire. A router holds two instruments of different
// languages; a rack has a port per channel; a layout holds typefaces.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay, RUN_CODES } from "../index.js";
import { workbench, composedOf } from "../../workbench/index.js";
import { defineRuntime, list, run as runFile } from "../../define/index.js";
import { bell, board, rack, sender, layout, typeface } from "../../define/fixtures/families.js";
import { composedFrom } from "./helpers.js";

const demand = () => ({ demand: true });
const tick = (/** @type {number} */ s) => () => ({ tick: s });
/** A state that keeps what a part was handed, as text. */
const KEPT = { state: { got: list("str", 200) } };
const keep = (/** @type {any} */ s, /** @type {unknown[]} */ ...what) => ({ got: [...s.got, ...what.map((x) => JSON.stringify(x))] });
/** @param {any} run @param {string} part */
const got = (run, part) => run.state(part).got.map((/** @type {string} */ x) => JSON.parse(x));
/** @param {any} run */
const codes = (run) => run.diagnostics.map((/** @type {any} */ d) => d.code);

// ---- the router and its instruments ----

/**
 * A router that pushes what `push` says at each of its ticks, a bell and a pedal board that keep what reaches them.
 * @param {(events: any, ctx: any, n: number) => void} push @param {{ max?: number }} [o]
 */
function routed(push, o = {}) {
  const Bell = bell(KEPT), Board = board({}, KEPT), Router = sender();
  const runtimes = [
    defineRuntime(Router, { clock: tick(1 / 8), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => { push(ctx.events.send, ctx, s.t); return { t: s.t + 1, level: s.level }; }, events: { out: { send: o.max ?? 2 } } }),
    defineRuntime(Bell, { clock: demand, init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, ...ctx.inputs.ring), events: { out: { rang: 1 }, in: { ring: 8 } } }),
    defineRuntime(Board, { clock: demand, init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, ...ctx.inputs.stomp.up), events: { in: { stomp: 8, reset: 1 } } }),
  ];
  // the composing file, as a host calls it
  const file = () => {
    const low = /** @type {any} */ (Bell("low"));
    const feet = /** @type {any} */ (Board("feet")).pedal("up", { travel: 1 });
    const r = /** @type {any} */ (Router("r")).instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
    return workbench("w").part(r).part(low).part(feet).wireEach(r.out.send).show("state");
  };
  const { record, diagnostics } = runFile(file);
  assert.deepEqual(diagnostics, []);
  const composed = composedOf(/** @type {Record<string, any>} */ (record)).composed;
  return { composed, runtimes, run: (/** @type {any} */ more = {}) => createRun(composed, { runtimes, ...more }) };
}

test("a router's two to members of different seams reach their instruments, each record filled from the named input's defaults", () => {
  const g = routed((send, _ctx, n) => { if (n === 0) { send["low.ring"].push({ pitch: 60 }); send["feet.stomp.up"].push({ hold: true }); } });
  const run = g.run({ taps: ["r.out.send.low.ring"] });
  run.runUntil(0.5);
  assert.deepEqual(run.diagnostics, []);
  assert.deepEqual(got(run, "low"), [{ pitch: 60, velocity: 1 }]);
  assert.deepEqual(got(run, "feet"), [{ hold: true, force: 1 }]);
  // the record leaves the member whole: a tap sees it so
  assert.deepEqual(run.tapped("r.out.send.low.ring").map((x) => x.record), [{ pitch: 60, velocity: 1 }]);
  assert.ok(replay(g.composed, { runtimes: g.runtimes, taps: ["r.out.send.low.ring"] }, run.record()).ok);
});

test("a record pushed to a to member that does not fit the named input's seam stops the sender with N002", () => {
  for (const bad of [{ pich: 60 }, { pitch: "c" }, {}, { pitch: 1, extra: 2 }]) {
    const run = routed((send, _ctx, n) => { if (n === 0) send["low.ring"].push(bad); }).run();
    run.runUntil(0.5);
    assert.deepEqual(codes(run), ["N002"], JSON.stringify(bad));
    assert.match(run.diagnostics[0].message, /events\.send\.low\.ring.*low\.in\.ring/);
    assert.deepEqual(got(run, "low"), []);
  }
});

test("a push to a name that is no member is N018, whether the runtime catches the refusal or not", () => {
  for (const how of /** @type {Array<[string, (send: any) => void]>} */ ([
    ["push", (send) => send["low.rnig"].push({ pitch: 1 })],
    ["caught", (send) => { try { send["low.rnig"].push({ pitch: 1 }); } catch { /* the runtime swallows it */ } }],
    ["assigned", (send) => { send["low.rnig"] = [{ pitch: 1 }]; }],
  ])) {
    const run = routed((send, _ctx, n) => { if (n === 1) how[1](send); else if (n === 0) send["low.ring"].push({ pitch: 1 }); }).run();
    run.runUntil(0.5);
    assert.deepEqual(codes(run), ["N018"], how[0]);
    assert.match(run.diagnostics[0].message, /events\.send has no member 'low\.rnig'.*low\.ring, feet\.stomp\.up/);
    // what the step before it sent stands, and the instruments run on
    assert.equal(got(run, "low").length, 1);
  }
  assert.ok(Object.hasOwn(RUN_CODES, "N018"));
});

test("a runtime's max is per member, per step: each member takes its own, and one past it is N002", () => {
  const g = routed((send, _ctx, n) => {
    if (n === 0) { for (let i = 0; i < 2; i++) { send["low.ring"].push({ pitch: i }); send["feet.stomp.up"].push({}); } }
    if (n === 1) { send["feet.stomp.up"].push({}); for (let i = 0; i < 3; i++) send["low.ring"].push({ pitch: i }); }
  });
  const run = g.run();
  run.runUntil(0);
  assert.deepEqual(codes(run), []);
  assert.equal(got(run, "low").length, 2);
  assert.equal(got(run, "feet").length, 2);
  run.runUntil(0.5);
  assert.deepEqual(codes(run), ["N002"]);
  assert.match(run.diagnostics[0].message, /events\.send\.low\.ring: 3 records.*at most 2 per step per member/);
  // the step is refused whole, as past a port's max; what earlier steps sent stands
  assert.equal(got(run, "low").length, 2);
  assert.equal(got(run, "feet").length, 2);
});

test("events and inputs of a family hold one entry per member and no other key", () => {
  /** @type {any} */
  let seen = null;
  const run = routed((_, ctx, n) => { if (n === 0) seen = { keys: Object.keys(ctx.events.send), has: "nope" in ctx.events.send }; }).run();
  run.runUntil(0);
  assert.deepEqual(seen, { keys: ["low.ring", "feet.stomp.up"], has: false });
  assert.deepEqual(codes(run), []);
});

// ---- a rack: a port per channel ----


/** A rack's runtime: it keeps its inputs by member and pushes a peak per channel with the step's number. */
const rackRuntime = (/** @type {any} */ Rack, /** @type {number} */ period = 1 / 8) => defineRuntime(Rack, {
  clock: tick(period),
  init: () => ({ got: [] }),
  step: (/** @type {any} */ s, /** @type {any} */ ctx) => {
    const n = s.got.length;
    for (const ch of Object.keys(ctx.events.peak)) ctx.events.peak[ch].push({ db: n });
    return keep(s, { level: ctx.inputs.level, cue: ctx.inputs.cue, master: ctx.inputs.master, rev: ctx.inputs.$rev.level });
  },
  events: { out: { peak: 1 }, in: { cue: 8 } },
});

/** A meter: it keeps the peaks it takes. */
const METER = () => bell({ ...KEPT, name: "meter", ports: { in: { peak: { seam: "Event<{ db: f64 }>", note: "a peak" }, gain: { seam: "f64", default: 0, note: "a gain" } } } });

/** A rack with channels kick and hat, its kick peaks wired to a meter on a slow tick. */
function racked(/** @type {{ channels?: string[], wired?: string, slow?: number }} */ o = {}) {
  const Rack = rack(KEPT), Meter = METER();
  const make = (/** @type {string[]} */ channels) => channels.reduce((b, c) => /** @type {any} */ (b).channel(c), /** @type {any} */ (Rack("drums")));
  const runtimes = [
    rackRuntime(Rack),
    defineRuntime(Meter, { clock: tick(o.slow ?? 1), init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, ...ctx.inputs.peak), events: { in: { peak: 100 } } }),
  ];
  const drums = make(o.channels ?? ["kick", "hat"]), meter = /** @type {any} */ (Meter("vu"));
  const composed = composedFrom(workbench("w").part(drums).part(meter).wire(drums.out.peak[o.wired ?? "kick"], meter.in.peak).show("state"));
  return { composed, runtimes, rebuild: (/** @type {string[]} */ channels, /** @type {number} */ T) => ({ kind: "rebuild", part: "drums", T, record: make(channels).build() }) };
}

test("an input family reaches the runtime per member: a value, or an Event input's records", () => {
  const g = racked();
  const run = createRun(g.composed, { runtimes: g.runtimes });
  run.input({ kind: "in", T: 0.25, part: "drums", name: "cue.hat", value: {} });
  run.runUntil(0.25);
  assert.deepEqual(run.diagnostics, []);
  const last = got(run, "drums").at(-1);
  assert.deepEqual(last, { level: { kick: 1, hat: 1 }, cue: { kick: [], hat: [{ gain: 1 }] }, master: 1, rev: { kick: null, hat: null } });
});

test("an in input to a member the part lacks, or to a family, is refused", () => {
  const g = racked();
  const run = createRun(g.composed, { runtimes: g.runtimes });
  for (const name of ["cue.snare", "cue", "level.kick", "peak.kick"]) assert.throws(() => run.input({ kind: "in", T: 1, part: "drums", name, value: {} }), /N011/, name);
  assert.equal(run.log.inputs.length, 0);
});

test("a run with families replays to the same state from its log, across a rebuild that adds a member", () => {
  const g = racked();
  const run = createRun(g.composed, { runtimes: g.runtimes });
  run.input({ ...g.rebuild(["kick", "hat", "tom"], 0.5) });
  // the member the rebuild adds takes records, from its stamp on: logged before the rebuild has applied
  run.input({ kind: "in", T: 0.75, part: "drums", name: "cue.tom", value: { gain: 3 } });
  run.runUntil(2);
  assert.deepEqual(run.diagnostics, []);
  assert.ok(run.builds.every((/** @type {any} */ b) => b.ok), JSON.stringify(run.builds));
  const states = got(run, "drums");
  assert.deepEqual(Object.keys(states.at(-1).level), ["kick", "hat", "tom"]);
  assert.ok(states.some((/** @type {any} */ x) => x.cue.tom?.[0]?.gain === 3));
  const again = replay(g.composed, { runtimes: g.runtimes }, run.record());
  assert.deepEqual(again.ok, true, JSON.stringify(again));
  // and a run given the whole log at once makes the same state
  const whole = createRun(g.composed, { runtimes: g.runtimes, inputs: run.log.inputs });
  whole.runUntil(2);
  assert.deepEqual(whole.state("drums"), run.state("drums"));
  assert.deepEqual(whole.state("vu"), run.state("vu"));
});

test("a rewind across records queued for members restores each queue", () => {
  const g = racked();
  const make = () => createRun(g.composed, { runtimes: g.runtimes, checkpointEvery: 0.25 });
  const straight = make();
  straight.runUntil(0.5);
  const run = make();
  run.input({ kind: "in", T: 1.5, part: "drums", name: "cue.hat", value: { gain: 2 } });
  run.runUntil(2.5);
  // the wired member's queue holds records between the meter's ticks, and the unwired one's too
  run.rewind(0.5);
  assert.deepEqual(run.state("vu"), straight.state("vu"));
  run.runUntil(2);
  straight.runUntil(2);
  assert.deepEqual(run.state("vu"), straight.state("vu"));
  assert.deepEqual(run.state("drums"), straight.state("drums"));
  assert.equal(got(run, "vu").length, 17);
});

test("a rewind past the rebuild that added a member takes the member and its queue back", () => {
  const g = racked();
  const run = createRun(g.composed, { runtimes: g.runtimes, checkpointEvery: 0.25 });
  run.input({ ...g.rebuild(["kick", "hat", "tom"], 0.5) });
  run.input({ kind: "in", T: 0.75, part: "drums", name: "cue.tom", value: {} });
  run.runUntil(1);
  run.rewind(0.25);
  assert.deepEqual(Object.keys(got(run, "drums").at(-1).level), ["kick", "hat"]);
  assert.throws(() => run.input({ kind: "in", T: 1, part: "drums", name: "cue.tom", value: {} }), /N011/);
  assert.deepEqual(Object.keys(run.stats().dropped), []);
});

test("a rebuild that takes away a member with a wire on it fails, and the previous revision runs on", () => {
  const g = racked();
  const run = createRun(g.composed, { runtimes: g.runtimes });
  run.input({ ...g.rebuild(["hat"], 0.5) });
  run.runUntil(2);
  const [b] = /** @type {any[]} */ (run.builds);
  assert.equal(b.ok, false);
  assert.deepEqual(b.diagnostics.map((/** @type {any} */ d) => d.code), ["S111"]);
  assert.match(b.diagnostics[0].message, /drums\.out\.peak\.kick → vu\.in\.peak/);
  assert.deepEqual(Object.keys(got(run, "drums").at(-1).level), ["kick", "hat"]);
  assert.equal(got(run, "vu").length > 8, true);
});

test("a rebuild that takes away a member no wire holds drops what waited for it, and says so", () => {
  const g = racked();
  const run = createRun(g.composed, { runtimes: g.runtimes });
  run.input({ kind: "in", T: 0.4, part: "drums", name: "cue.hat", value: {} });
  // logged behind the rebuild that removes the member, at a stamp where the member could still be there
  run.input({ ...g.rebuild(["kick"], 0.5) });
  assert.throws(() => run.input({ kind: "in", T: 0.75, part: "drums", name: "cue.snare", value: {} }), /N011/);
  run.input({ kind: "in", T: 0.75, part: "drums", name: "cue.hat", value: {} });
  run.runUntil(1);
  assert.deepEqual(Object.keys(got(run, "drums").at(-1).cue), ["kick"]);
  assert.deepEqual(codes(run), ["N001", "N011"]);
  assert.ok(run.diagnostics.every((/** @type {any} */ d) => d.severity === "warning"));
  assert.ok(replay(g.composed, { runtimes: g.runtimes }, run.record()).ok);
});

test("a rebuild that adds a required input member no wire feeds fails with S113", () => {
  const Face = typeface(), Layout = layout({ ...KEPT });
  const serif = /** @type {any} */ (Face("serif")), mono = /** @type {any} */ (Face("mono"));
  const sheet = (/** @type {any[]} */ ...faces) => faces.reduce((b, f) => b.face(f), /** @type {any} */ (Layout("sheet")));
  const runtimes = [
    defineRuntime(Face, { clock: demand, init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { out: { glyph: 1 } } }),
    defineRuntime(Layout, { clock: tick(1 / 4), init: () => ({ got: [] }), step: (/** @type {any} */ s) => s, events: { in: { glyphs: 4 } } }),
  ];
  const one = sheet(serif);
  const composed = composedFrom(workbench("book").part(serif).part(one).wire(serif.out.height, one.in.height.serif).show("state"));
  const run = createRun(composed, { runtimes });
  run.input({ kind: "rebuild", part: "sheet", T: 0.5, record: sheet(serif, mono).build() });
  run.runUntil(1);
  assert.deepEqual(run.builds[0].diagnostics.map((/** @type {any} */ d) => d.code), ["S113"]);
});

// ---- a layout and its typefaces: an each input family, and a declared output ----

test("a declared output reaches a value input with no step of its producer, even one whose init failed", () => {
  const Face = typeface(), Layout = layout({ ...KEPT });
  const serif = /** @type {any} */ (Face("serif")).xheight(7), mono = /** @type {any} */ (Face("mono"));
  const sheet = /** @type {any} */ (Layout("sheet")).face(serif).face(mono);
  const runtimes = [
    defineRuntime(Face, { clock: demand, init: () => { throw new Error("never"); }, step: (/** @type {any} */ s) => s, events: { out: { glyph: 1 } } }),
    defineRuntime(Layout, { clock: tick(1 / 4), init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, { height: ctx.inputs.height, glyphs: ctx.inputs.glyphs }), events: { in: { glyphs: 4 } } }),
  ];
  const composed = composedFrom(workbench("book").part(serif).part(mono).part(sheet)
    .wire(serif.out.height, sheet.in.height.serif).wire(mono.out.height, sheet.in.height.mono).show("state"));
  const run = createRun(composed, { runtimes });
  assert.equal(run.output("serif", "height"), 7);
  run.runUntil(0);
  assert.deepEqual(got(run, "sheet"), [{ height: { serif: 7, mono: 5 }, glyphs: { serif: [], mono: [] } }]);
  assert.ok(replay(composed, { runtimes }, run.record()).ok);
  // a rebuild of the producer changes what is read, with no step of it
  run.input({ kind: "rebuild", part: "serif", T: 0.5, record: /** @type {any} */ (Face("serif")).xheight(9).build() });
  run.runUntil(0.5);
  assert.equal(got(run, "sheet").at(-1).height.serif, 7, "the rebuild's init failed too, so the record in force stays");
});

test("a declared output is read from the record in force after its producer's rebuild, and sets a param by wire", () => {
  const Face = typeface({ state: { t: "f64", level: "f64" } }), Layout = layout({ ...KEPT });
  const serif = /** @type {any} */ (Face("serif")).xheight(7);
  const sheet = /** @type {any} */ (Layout("sheet")).face(serif);
  const runtimes = [
    defineRuntime(Face, { clock: demand, init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events: { out: { glyph: 1 } } }),
    defineRuntime(Layout, { clock: tick(1 / 4), init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, ctx.inputs.height), events: { in: { glyphs: 4 } } }),
  ];
  const composed = composedFrom(workbench("book").part(serif).part(sheet).wire(serif.out.height, sheet.in.height.serif).show("state"));
  const run = createRun(composed, { runtimes });
  run.input({ kind: "rebuild", part: "serif", T: 0.5, record: /** @type {any} */ (Face("serif")).xheight(9).build() });
  run.runUntil(0.5);
  assert.deepEqual(got(run, "sheet"), [{ serif: 7 }, { serif: 7 }, { serif: 9 }]);
  assert.ok(replay(composed, { runtimes }, run.record()).ok);
});

test("a member of an each output family and a member of an input family are wired by queue, one per member", () => {
  const Face = typeface(), Layout = layout({ ...KEPT });
  const serif = /** @type {any} */ (Face("serif")), mono = /** @type {any} */ (Face("mono"));
  const sheet = /** @type {any} */ (Layout("sheet")).face(serif).face(mono);
  const glyphs = (/** @type {number} */ code) => defineRuntime(Face, { clock: tick(1 / 8), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => { if (s.t === 0) ctx.events.glyph.push({ code: ctx.part === "serif" ? code : code + 1 }); return { t: 1, level: 0 }; }, events: { out: { glyph: 1 } } });
  const runtimes = [glyphs(65), defineRuntime(Layout, { clock: demand, init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, ctx.inputs.glyphs), events: { in: { glyphs: 4 } } })];
  const composed = composedFrom(workbench("book").part(serif).part(mono).part(sheet)
    .wire(serif.out.height, sheet.in.height.serif).wire(mono.out.height, sheet.in.height.mono)
    .wire(serif.out.glyph, sheet.in.glyphs.serif).wire(mono.out.glyph, sheet.in.glyphs.mono).show("state"));
  const run = createRun(composed, { runtimes });
  run.runUntil(0);
  assert.deepEqual(got(run, "sheet").at(-1), { serif: [{ code: 65, advance: 1 }], mono: [{ code: 66, advance: 1 }] });
});

test("a half-composed workbench runs: an uncovered or left member is pushed and delivered nowhere, its instrument no part", () => {
  const Bell = bell(KEPT), Router = sender();
  const runtimes = [
    defineRuntime(Router, { clock: tick(1 / 8), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => { for (const m of Object.keys(ctx.events.send)) ctx.events.send[m].push({ pitch: 1 }); return s; }, events: { out: { send: 1 } } }),
    defineRuntime(Bell, { clock: demand, init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, ...ctx.inputs.ring), events: { out: { rang: 1 }, in: { ring: 8 } } }),
  ];
  const low = /** @type {any} */ (Bell("low")), high = /** @type {any} */ (Bell("high"));
  const r = /** @type {any} */ (Router("r")).instrument(low).instrument(high).route("one", low.in.ring).route("two", high.in.ring);
  const c = workbench("w").part(r).part(low).wire(r.out.send.low.ring, low.in.ring).show("state");
  assert.deepEqual(c.check().map((/** @type {any} */ d) => d.code), ["S126"]);
  const run = createRun(composedFrom(c), { runtimes });
  run.runUntil(0);
  // the member whose instrument is no part is warned of (N019), once; nothing else is said
  assert.deepEqual(run.diagnostics.map((/** @type {any} */ d) => [d.code, d.severity, d.member]), [["N019", "warning", "high.ring"]]);
  assert.equal(got(run, "low").length, 1);
});

test("a step that replaces a family with some of its members pushes nothing for the others, and the run goes on", () => {
  const Bell = bell(KEPT), Router = sender();
  const runtimes = [
    defineRuntime(Router, { clock: tick(1 / 8), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => { if (s.t === 0) ctx.events.send = { "low.ring": [{ pitch: 1 }] }; return { t: 1, level: 0 }; }, events: { out: { send: 1 } } }),
    defineRuntime(Bell, { clock: demand, init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, ...ctx.inputs.ring), events: { out: { rang: 1 }, in: { ring: 8 } } }),
  ];
  const low = /** @type {any} */ (Bell("low")), high = /** @type {any} */ (Bell("high"));
  const r = /** @type {any} */ (Router("r")).instrument(low).instrument(high).route("one", low.in.ring).route("two", high.in.ring);
  const composed = composedFrom(workbench("w").part(r).part(low).part(high).wireEach(r.out.send).show("state"));
  const run = createRun(composed, { runtimes });
  run.runUntil(0.5);
  assert.deepEqual(run.diagnostics, []);
  assert.deepEqual(got(run, "low"), [{ pitch: 1, velocity: 1 }]);
  assert.deepEqual(got(run, "high"), []);
});

test("an Event input member a rebuild adds reads the same $rev as the members the run started with", () => {
  const Rack = rack(KEPT);
  const make = (/** @type {string[]} */ channels) => channels.reduce((b, c) => /** @type {any} */ (b).channel(c), /** @type {any} */ (Rack("drums")));
  const runtimes = [defineRuntime(Rack, { clock: tick(1 / 4), init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => keep(s, ctx.inputs.$rev.cue), events: { out: { peak: 1 }, in: { cue: 8 } } })];
  const composed = composedFrom(workbench("w").part(make(["kick"])).show("state"));
  const run = createRun(composed, { runtimes, checkpointEvery: 0.25 });
  const add = () => run.input({ kind: "rebuild", part: "drums", T: 0.5, record: make(["kick", "tom"]).build() });
  add();
  run.runUntil(0.5);
  const rev = got(run, "drums").at(-1);
  assert.equal(rev.tom, rev.kick);
  const fresh = createRun(run.composed, { runtimes });
  fresh.runUntil(0);
  assert.deepEqual(got(fresh, "drums").at(-1), rev);
  const hashes = [...run.hashes];
  run.rewind(0.25);
  add();
  run.runUntil(0.5);
  assert.deepEqual(run.hashes, hashes);
});

test("createRun sizes each member's queue by its family's max (S116)", () => {
  const g = racked({ slow: 1 });
  const small = [g.runtimes[0], defineRuntime(g.runtimes[1].grammar, { clock: tick(1), init: () => ({ got: [] }), step: (/** @type {any} */ s) => s, events: { in: { peak: 2 } } })];
  assert.throws(() => createRun(g.composed, { runtimes: small }), /S116 drums\.out\.peak\.kick → vu\.in\.peak can hold 8/);
});

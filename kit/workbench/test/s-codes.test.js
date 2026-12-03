// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// Every S code of the workbench, each placed at the call the design's table names ("Placing every S diagnostic"):
// a wire's at its .wire or .wireEach, an edge's at its .edge, a part's at its .part, a loop's at its first wire, the
// clock's at .clock, the tree's at .show, and the name's and S121 at the opening.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { defineUI, stack } from "../../define/index.js";
import { bell, board, rack, sender } from "../../define/fixtures/families.js";
import { page, composedOf, WORKBENCH_CODES } from "../index.js";
import { seen, check, codes, errors, here, one, px, tiny, port, out, event, runtimeOf, ends, pair, twoSides, spokenInItsOwnWords, workbench } from "./helpers.js";

// ---- the wires ----

const num = () => ({ a: tiny("prod", { out: { o: out("f64") } }, {}), b: tiny("cons", { in: { i: port("f64"), j: port("f64"), q: event("{ n: f64 }") }, out: { o: out("f64") } }, {}) });

test("S102 at the opening for a name that is no address", () => {
  const A = tiny("prod", {}, {});
  const line = here(); const w = workbench("My Bench").part(A("a"));
  one(check(w.show(A("b"))).filter((d) => d.code === "S102"), "S102", line, /lowercase letters, digits and -/);
});

test("S102 for a part named page, at its .part", () => {
  const A = tiny("prod", {}, {});
  const p = A("page"), a = A("a");
  const w = workbench("t").part(a);
  const line = here(); const x = w.part(p).show(a);
  one(check(x), "S102", line, /the built-in page's name/);
});

test("S102 for an option on a param wire, overflow on a value wire and a second .wireEach, each at its call", () => {
  const { a: A, b: B } = num();
  const a = A("a"), b = B("b").param("gain", { value: 1 });
  const start = () => workbench("t").part(a).part(b);
  let w = start();
  let line = here(); const p = w.wire(a.out.o, b.param.gain, {}).show(a);
  one(check(p), "S102", line, /a param wire takes no options/);
  const c = B("c");
  w = workbench("t").part(a).part(c);
  line = here(); const x = w.wire(a.out.o, c.in.i, { overflow: "keepLast" }).show(a);
  one(errors(check(x)), "S102", line, /overflow is for an Event wire/);
  const low = bell()("low"), r = sender()("r").instrument(low).route("one", low.in.ring);
  const y = workbench("t").part(r).part(low).wireEach(r.out.send);
  line = here(); const z = y.wireEach(r.out.send).show(r);
  one(errors(check(z)), "S102", line, /called twice for one family/);
});

test("S112 at the second wire, naming the first's line; for a param too", () => {
  const { a: A, b: B } = num();
  const a = A("a"), b = B("b").param("gain", { value: 1 });
  let first = here(); const w = workbench("t").part(a).part(b).wire(a.out.o, b.in.i);
  const line = here(); const x = w.wire(a.out.o, b.in.i).show(a);
  const d = one(check(x), "S112", line, new RegExp(`line ${first}\\b`), /an input takes one wire/);
  twoSides(d);
  first = here(); const v = workbench("t").part(a).part(b).wire(a.out.o, b.param.gain);
  const again = here(); const y = v.wire(a.out.o, b.param.gain).show(a);
  one(check(y), "S112", again, /a param takes one wire/);
});

test("S113 at the part with the required input, and not for an input a refused wire meant to feed", () => {
  const A = tiny("prod", { out: { o: out("str") } }, {}), B = tiny("cons", { in: { i: { seam: "f64", required: true, note: "n" } } }, {});
  const a = A("a"), b = B("b");
  const w = workbench("t").part(a);
  const line = here(); const x = w.part(b).show(a);
  one(check(x), "S113", line, /required input b\.in\.i \(f64\) has no wire/);
  assert.deepEqual(codes(check(workbench("t").part(a).part(b).wire(a.out.o, b.in.i).show(a))), ["S201"]);
});

test("S114 at the wire from a part to itself", () => {
  const { b: B } = num();
  const b = B("b");
  const line = here(); const w = workbench("t").part(b).wire(b.out.o, b.in.i).show(b);
  one(check(w), "S114", line, /an input of its own part/);
});

const looped = () => {
  const N = tiny("node", { in: { i: port("f64") }, out: { o: out("f64") } }, {});
  return { x: N("x"), y: N("y") };
};

test("S115 at the loop's first wire, naming the loop; one delayed wire breaks it", () => {
  const { x, y } = looped();
  const w = workbench("t").part(x).part(y);
  const line = here(); const v = w.wire(x.out.o, y.in.i).wire(y.out.o, x.in.i);
  const d = one(check(v.show(x)), "S115", line, /x → y → x/, /delay: true/);
  twoSides(d);
  assert.deepEqual(check(workbench("t").part(x).part(y).wire(x.out.o, y.in.i).wire(y.out.o, x.in.i, { delay: true }).show(x)), []);
});

test("S116 at the wire: an error, or a warning with an overflow policy; at the .wireEach that made the wire", () => {
  const low = bell(), senders = sender();
  runtimeOf(low, { out: { rang: 1 }, in: { ring: 2 } });
  runtimeOf(senders, { out: { send: 3 } });
  const b = low("low"), r = senders("r").instrument(b).route("one", b.in.ring);
  const start = () => workbench("t").part(r).part(b);
  let w = start();
  let line = here(); const x = w.wireEach(r.out.send).show(r);
  let d = one(check(x), "S116", line, /r\.out\.send\.low\.ring → low\.in\.ring can hold 3/, /in: \{ ring: 3 \}/);
  assert.equal(d.severity, "error");
  twoSides(d);
  w = start();
  line = here(); const y = w.wire(r.out.send.low.ring, b.in.ring, { overflow: "keepLast" }).show(r);
  d = one(check(y), "S116", line, /keeps the newest 2/);
  assert.equal(d.severity, "warning");
  assert.equal(composedOf(y.build()).composed.wires[0].overflow, "keepLast");
});

test("S117 at the loop's first param wire", () => {
  const { b: B } = num();
  const b = B("b").param("gain", { value: 1 });
  const line = here(); const w = workbench("t").part(b).wire(b.out.o, b.param.gain).show(b);
  one(check(w), "S117", line, /a param of its own part/);
});

test("S118 warns at a param wire whose producer ticks", () => {
  const { a: A, b: B } = num();
  runtimeOf(A, {}, () => ({ tick: 1 / 8 }));
  const a = A("a"), b = B("b").param("gain", { value: 1 });
  const w = workbench("t").part(a).part(b);
  const line = here(); const x = w.wire(a.out.o, b.param.gain).show(a);
  const d = one(check(x), "S118", line, /a ticks every 1\/8 s/);
  assert.equal(d.severity, "warning");
  x.build();
});

test("S201 to S208 at the wire, with both sides", () => {
  const cases = [
    ["S201", event("{ n: f64 }"), port("f64"), undefined],
    ["S202", event("{ n: f64 }"), event("{ n: f64, kind: str }"), undefined],
    ["S203", out("'a' | 'b'"), port("'a'"), undefined],
    ["S204", out("list<f64, 8>"), port("list<f64, 4>"), undefined],
    ["S205", event("{ n: f64 }"), event("{ n: f64 }"), { rename: { n: "q" } }],
    ["S207", event("{ n: f64 }"), event("{ n: f64 }"), { set: { kind: 1 } }],
    ["S208", event("{ n: f64 }"), event("{ n: f64 }"), { set: { n: 1 } }],
  ];
  for (const [code, o, i, opts] of cases) {
    const w = pair(o, i, { opts });
    const d = check(w);
    assert.deepEqual(codes(d), [code]);
    twoSides(d[0]);
  }
  const { a, b } = ends(event("{ total: f64 }"), event("{ points: f64 = 1 }"));
  const w = workbench("t").part(a).part(b);
  const line = here(); const x = w.wire(a.out.o, b.in.i).show(a);
  const d = one(check(x), "S206", line, /drops total/, /rename: \{ total: "points" \}/);
  assert.equal(d.severity, "warning");
});

test("S251, S252, S254 and S255 at the wire", () => {
  const cell = { cell: px };
  const apart = ends(out("point2@px"), port("point2@cell"), { fb: cell });
  const w = workbench("t").part(apart.a).part(apart.b);
  const line = here(); const x = w.wire(apart.a.out.o, apart.b.in.i).show(apart.a);
  one(check(x), "S251", line, /no frame path joins them/, /\.edge\(a\.frame\.px, b\.frame\.cell, "fit"\)/);
  assert.deepEqual(codes(check(pair(out("f64@px"), port("f64")))), ["S252"]);
  assert.deepEqual(codes(check(pair(out("f64@px"), port("f64@px"), { rel: { scale: [2, 3] } }))), ["S254"]);
  assert.deepEqual(codes(check(pair(out("point2@px"), port("vec2@px"), { rel: { scale: 1 } }))), ["S255"]);
});

// ---- the edges ----

test("S253, S256 and S257 at the .edge; a refused edge's wire is not also S251", () => {
  const cell = { cell: px };
  const one3 = { solid: { dims: 3, note: "n" } };
  const { a, b } = ends(out("point2@px"), port("point2@cell"), { fb: cell });
  const w = workbench("t").part(a).part(b).edge(a.frame.px, b.frame.cell, { scale: 2 });
  let line = here(); const again = w.edge(a.frame.px, b.frame.cell, { scale: 3 }).wire(a.out.o, b.in.i).show(a);
  one(check(again), "S253", line, /a path already joins the two frames/, /\.edge at line/);
  const bare = ends(out("point2@px"), port("point2@cell"), { fb: { cell: { dims: 2, note: "n" } } });
  const v = workbench("t").part(bare.a).part(bare.b);
  line = here(); const fit = v.edge(bare.a.frame.px, bare.b.frame.cell, "fit").wire(bare.a.out.o, bare.b.in.i).show(bare.a);
  one(check(fit), "S256", line, /cons\.cell declares no extent/);
  for (const [edge, says] of [[{ scale: 0 }, /a scale of 0/], [{ scale: [1, 2, 3] }, /one per axis/], [{ scale: 1, anchor: ["min"] }, /one per axis/]]) {
    const u = workbench("t").part(a).part(b);
    line = here(); const x = u.edge(a.frame.px, b.frame.cell, edge).wire(a.out.o, b.in.i).show(a);
    one(check(x), "S257", line, says, /\.edge\(a\.frame\.px, b\.frame\.cell/);
  }
  line = here(); const self = workbench("t").part(a).edge(a.frame.px, a.frame.px, { scale: 1 }).show(a);
  one(check(self), "S257", line, /two frames of one part/);
  const solid = ends(out("f64"), port("f64"), { fb: one3 });
  const start = () => workbench("t").part(solid.a).part(solid.b);
  let s = start();
  line = here(); const dims = s.edge(solid.a.frame.px, solid.b.frame.solid, { scale: 1 }).show(solid.a);
  one(check(dims), "S257", line, /an edge joins frames of one dims/);
  s = start();
  line = here(); const fitted = s.edge(solid.a.frame.px, solid.b.frame.solid, "fit").show(solid.a);
  one(check(fitted), "S256", line, /fit maps one extent onto another of the same dims/);
});

test("S253 for a Dialect's own edges that disagree is at the part", () => {
  const A = tiny("prod", {}, { px, big: px }, () => [{ from: "px", to: "big", scale: 2 }, { from: "px", to: "big", scale: 3 }]);
  const a = A("a"), w = workbench("t");
  const line = here(); const x = w.part(a).show(a);
  one(check(x), "S253", line, /the prod Dialect's edges relate/);
});

// ---- the page ----

const knobs = (n, controls, input = "volume") => {
  const G = tiny(n, { in: { [input]: event("{ value: f64 }"), key: event("{ key: str, value: f64 }") } }, {});
  defineUI(G, { controls });
  return G;
};
const slider = { kind: "number", min: 0, max: 1, value: 0 };

test("S111 at the wire: a page Control no part declares, and a scoped one named for a part that does not declare it", () => {
  const A = knobs("amp", { volume: slider, key: { ...slider, each: () => [{ key: "a" }] } }), B = tiny("cons", { in: { i: event("{ key: str, value: f64 }") } }, {});
  const a = A("a"), b = B("b");
  const start = () => workbench("t").part(a).part(b).wire(page.out.volume, a.in.volume).wire(page.out.key, a.in.key);
  let w = start();
  let line = here(); const x = w.wire(page.out.volum, b.in.i).show(a);
  one(errors(check(x)), "S111", line, /the page has no Control 'volum'/, /volume/);
  w = start();
  line = here(); const y = w.wire(page.out.key, b.in.i).show(a);
  one(errors(check(y)), "S111", line, /page\.out\["a\.key"\]/);
});

test("S119 at the second part's .part, S130 at its .wire, S129 at the second part, S121 at the opening", () => {
  const A = knobs("amp", { volume: slider }), B = knobs("mix", { volume: { ...slider, max: 2 } });
  const a = A("a"), b = B("b");
  const w = workbench("t").part(a);
  let line = here(); const x = w.part(b).wire(page.out.volume, a.in.volume).wire(page.out.volume, b.in.volume);
  one(errors(check(x.show(a))), "S119", line, /part 'a' \(amp\), which declares/);
  const again = workbench("t").part(a);
  line = here(); const y = again.wire(page.out.volume, a.in.volume).show(a);
  assert.equal(one(check(y), "S130", line, /delete it/).severity, "warning");
  const keyed = { ...slider, keys: { down: ["KeyA"], up: ["KeyD"] } };
  const K = knobs("one", { volume: keyed }), L = knobs("two", { pan: keyed }, "pan");
  const k = K("k"), l = L("l");
  const first = workbench("t").part(k);
  line = here(); const clash = first.part(l).show(k);
  one(check(clash), "S129", line, /'k\.volume' and 'l\.pan'/, /\.hide\(l\.in\.pan\)/);
  const opening = here(); const z = workbench("t").part(k).part(l).wire(page.out.volume, k.in.volume).wire(page.out.pan, l.in.pan).show(k);
  const s121 = check(z).filter((e) => e.code === "S121");
  one(s121.slice(0, 1), "S121", opening, /KeyA/);
});

// ---- the clock ----

test("S122 at .clock for audio, and S123 at .clock for a part that must tick", () => {
  const A = tiny("prod", {}, {});
  runtimeOf(A, {}, () => ({ frame: true }));
  const a = A("a"), start = () => workbench("t").part(a);
  let w = start();
  let line = here(); const x = w.clock("audio").show(a);
  one(check(x), "S122", line, /designed and not built/);
  w = start();
  line = here(); const y = w.clock("none").show(a);
  one(check(y), "S123", line, /part 'a' \(prod\) steps every display frame/);
  assert.deepEqual(check(start().show(a)), []);
});

test("a still workbench under .clock(\"none\") builds", () => {
  const A = tiny("lens", { out: { focal: out("f64") } }, {}), B = tiny("camera", { in: { focal: { seam: "f64", default: 50, note: "n" } } }, {});
  runtimeOf(A);
  runtimeOf(B);
  const a = A("a"), b = B("b");
  const w = workbench("bench").part(a).part(b).wire(a.out.focal, b.in.focal).clock("none").show(b);
  assert.deepEqual(check(w), []);
  assert.equal(composedOf(w.build()).composed.clock, "none");
});

// a tide gauge and its ledger: the gauge's clock reads how often its Program says to sample
const station = (/** @type {(record: any) => unknown} */ clock) => {
  const G = tiny("gauge", { out: { reading: event("{ n: f64 }") } }, {}), L = tiny("ledger", { in: { entry: event("{ n: f64 }") } }, {});
  runtimeOf(G, { out: { reading: 1 } }, clock);
  runtimeOf(L, { in: { entry: 64 } });
  const everyOf = (/** @type {number} */ every) => G("harbor").param("every", { value: every });
  return { G, L, everyOf };
};
const sampled = (/** @type {any} */ record) => ({ tick: record.params.every.value });

test("S128 at the .part of a part whose clock cannot be read, with what the runtime gave and how to fix it", () => {
  const { L, everyOf } = station(sampled);
  const harbor = everyOf(0), book = L("book");
  const start = workbench("tides").part(book);
  const line = here(); const w = start.part(harbor).wire(harbor.out.reading, book.in.entry).show(book);
  const d = one(check(w), "S128", line, /part 'harbor' \(gauge\)/, /\{ tick: 0 \}/, /\{ demand: true \}/, /\$\.<name>|param/, /gauge runtime/);
  assert.equal(d.severity, "error");
  assert.deepEqual([d.to.part, d.to.dialect], ["harbor", "gauge"]);
  assert.throws(() => composedOf(w.build()), "no run is offered a record it would refuse");
});

test("S128 says each way a clock fails to read: a throw, no object, and a tick that is no simple fraction", () => {
  const cases = [
    [() => { throw new Error("no such tide table"); }, /threw: no such tide table/],
    [() => undefined, /not nothing/],
    [() => ({ tick: Math.PI * 1e-9 }), /no simple fraction/],
    [() => ({ frame: true, demand: true }), /frame, demand/],
  ];
  for (const [clock, says] of cases) {
    const { everyOf } = station(clock);
    const harbor = everyOf(1);
    const line = here(); const w = workbench("tides").part(harbor).show(harbor);
    one(check(w), "S128", line, says);
  }
});

test("a clock that reads builds, whatever it reads: a tick, a frame or a demand clock", () => {
  for (const clock of [sampled, () => ({ frame: true }), () => ({ demand: true })]) {
    const { L, everyOf } = station(clock);
    const harbor = everyOf(0.5), book = L("book");
    const w = workbench("tides").part(harbor).part(book).wire(harbor.out.reading, book.in.entry).show(book);
    assert.deepEqual(errors(check(w)), []);
    assert.equal(composedOf(w.build()).composed.parts.length, 2);
  }
});

// ---- port families ----

const rig = () => {
  const low = bell()("low"), feet = board()("feet").pedal("up", { travel: 1 });
  const r = sender()("r").instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
  return { low, feet, r };
};

test("S124 and S125 at .leave", () => {
  const { low, feet, r } = rig(), rk = rack()("drums").channel("kick");
  const start = () => workbench("t").part(r).part(low).part(feet).part(rk).wireEach(r.out.send);
  let w = start();
  let line = here(); const x = w.wire(r.out.send.low.ring, low.in.damp).leave(r.out.send.low.ring);
  one(errors(check(x.show(r))).filter((d) => d.code === "S124"), "S124", line, /r\.out\.send\.low\.ring/);
  for (const handle of [low.out.rang, rk.out.peak.kick]) {
    w = start();
    line = here(); const y = w.leave(handle).show(r);
    one(errors(check(y)), "S125", line, /only a member of a `to` family is left/);
  }
});

test("S126 warns at the holder's .part, and S127 at the .wireEach", () => {
  const { low, feet, r } = rig();
  const w = workbench("t");
  let line = here(); const x = w.part(r).part(low).part(feet).wire(r.out.send.low.ring, low.in.ring).show(r);
  const d = one(check(x), "S126", line, /\.wire\(r\.out\.send\.feet\.stomp\.up, feet\.in\.stomp\.up\)/, /\.wireEach\(r\.out\.send\)/, /\.leave\(/);
  assert.equal(d.severity, "warning");
  const empty = sender()("e").instrument(low), v = workbench("t").part(empty).part(low);
  line = here(); const y = v.wireEach(empty.out.send).show(empty);
  one(check(y), "S127", line, /wires nothing/);
});

// ---- what the page shows ----

test("S405 at .show: a part's own layout stacks a view whose frame is not 2-D", () => {
  const A = tiny("prod", {}, { px, line: { dims: 1, note: "n", extent: () => ({ min: [0], max: [1] }) } });
  defineUI(A, { views: { plot: { element: "prod-plot", module: "./plot.js", frame: "px" }, bar: { element: "prod-bar", module: "./bar.js", frame: "line" } }, layout: stack("plot", "bar") });
  const a = A("a"), w = workbench("t").part(a);
  const line = here(); const x = w.show(a);
  one(check(x), "S405", line, /1 dims/);
});

after(() => {
  const found = new Set(seen.map((d) => d.code));
  assert.deepEqual(Object.keys(WORKBENCH_CODES).filter((c) => !found.has(c)), [], "every S code has a failing case");
  spokenInItsOwnWords();
});

test("the codes are the workbench's, and the retired numbers are not among them", () => {
  for (const c of ["S101", "S103", "S104", "S120", "S301"]) assert.equal(c in WORKBENCH_CODES, false, c);
});

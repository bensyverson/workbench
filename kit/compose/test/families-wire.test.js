// Wiring port families (draft-api part 3, "What a workbench Program writes"): a member handle as a wire's end,
// .wireEach and .leave, and their refusals. A router holds two instruments of different languages; a layout holds two
// typefaces, wired member by member.
import { test } from "node:test";
import assert from "node:assert/strict";
import { compose, COMPOSE_CODES, scanGlue } from "../index.js";
import { defineRuntime } from "../../define/index.js";
import { bell, board, rack, sender, layout, typeface, theremin, bay } from "../../define/fixtures/families.js";

const demand = () => ({ demand: true });
const still = (/** @type {any} */ grammar, /** @type {any} */ events, clock = demand) => defineRuntime(grammar, { clock, init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s, events });

/** A router "r" that names low.ring and feet.stomp.up, with the two instruments it holds. */
function rig() {
  const low = /** @type {any} */ (bell()("low"));
  const feet = /** @type {any} */ (board()("feet")).pedal("up", { travel: 1 });
  const r = /** @type {any} */ (sender()("r")).instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
  const spare = /** @type {any} */ (bell()("spare"));
  return { low, feet, r, spare };
}
/** A composition of the rig's three parts. @param {ReturnType<typeof rig>} g */
const base = (g) => /** @type {any} */ (compose("w")).part(g.r).part(g.low).part(g.feet);
/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
/** @param {any[]} ds */
const errors = (ds) => ds.filter((d) => d.severity === "error");
/** @param {any} c */
const wiresOf = (c) => c.build().wires.map((/** @type {any} */ w) => `${w.from} → ${w.to}`);

test("a to member is a wire's end: to the input it names, or to any other that fits", () => {
  const g = rig();
  const c = base(g).part(g.spare).wire(g.r.out.send.low.ring, g.spare.in.ring).wire(g.r.out.send.feet.stomp.up, g.feet.in.stomp.up);
  assert.deepEqual(errors(c.check()), []);
  assert.deepEqual(wiresOf(c), ["r.out.send.low.ring → spare.in.ring", "r.out.send.feet.stomp.up → feet.in.stomp.up"]);
  const [a, b] = c.build().wires;
  assert.deepEqual(a.fromMember, { port: "send", member: "low.ring" });
  assert.equal(a.toMember, undefined);
  assert.deepEqual(b.fromMember, { port: "send", member: "feet.stomp.up" });
  assert.deepEqual(b.toMember, { port: "stomp", member: "up" });
  assert.equal(b.delivery, "reliable");
  assert.equal(c.plan().length, 2);
  assert.match(c.plan()[1], /^r\.out\.send\.feet\.stomp\.up → feet\.in\.stomp\.up: /);
});

test(".wireEach wires each member to the input it names, with its options, and the plan prints each", () => {
  const g = rig();
  const c = base(g).wireEach(g.r.out.send, { delay: true });
  assert.deepEqual(errors(c.check()), []);
  assert.deepEqual(wiresOf(c), ["r.out.send.low.ring → low.in.ring", "r.out.send.feet.stomp.up → feet.in.stomp.up"]);
  assert.ok(c.build().wires.every((/** @type {any} */ w) => w.delay));
  assert.equal(c.plan().length, 2);
  assert.ok(c.plan().every((/** @type {string} */ l) => /; delayed/.test(l)));
});

test(".wireEach leaves a member a .wire starts from, and one a .leave names, in every order of the calls", () => {
  const build = (/** @type {number[]} */ order) => {
    const g = rig();
    const high = /** @type {any} */ (bell()("high"));
    const r = g.r.instrument(high).route("three", high.in.ring);
    let c = /** @type {any} */ (compose("w")).part(r).part(g.low).part(g.feet).part(high).part(g.spare);
    const calls = [
      () => c.wireEach(r.out.send, { delay: true }),
      () => c.wire(r.out.send.low.ring, g.spare.in.ring),
      () => c.leave(r.out.send.high.ring),
    ];
    for (const i of order) c = calls[i]();
    assert.deepEqual(c.check().filter((/** @type {any} */ d) => d.severity !== "warning"), []);
    return c.build();
  };
  const first = build([0, 1, 2]);
  assert.deepEqual(first.wires.map((/** @type {any} */ w) => `${w.from} → ${w.to} ${w.delay}`), ["r.out.send.low.ring → spare.in.ring false", "r.out.send.feet.stomp.up → feet.in.stomp.up true"]);
  for (const order of [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]]) assert.deepEqual(build(order).wires, first.wires, String(order));
});

test("a member no line covers is a warning that names it and the three lines; the record builds", () => {
  const g = rig();
  const c = base(g).wire(g.r.out.send.low.ring, g.low.in.ring);
  const ds = c.check();
  assert.deepEqual(codes(ds), ["S126"]);
  assert.equal(ds[0].severity, "warning");
  assert.match(ds[0].message, /r\.out\.send\.feet\.stomp\.up/);
  for (const line of [".wire(r.out.send.feet.stomp.up, feet.in.stomp.up)", ".wireEach(r.out.send)", ".leave(r.out.send.feet.stomp.up)"]) assert.ok(ds[0].fix.includes(line), `${line} in ${ds[0].fix}`);
  assert.equal(c.build().wires.length, 1);
  assert.deepEqual(codes(base(g).wire(g.r.out.send.low.ring, g.low.in.ring).leave(g.r.out.send.feet.stomp.up).check()), []);
});

test("a member both wired and left is S124; each alone is accepted", () => {
  const g = rig();
  const ds = base(g).wireEach(g.r.out.send).wire(g.r.out.send.low.ring, g.low.in.ring).leave(g.r.out.send.low.ring).check();
  assert.deepEqual(codes(ds), ["S124"]);
  assert.match(ds[0].message, /r\.out\.send\.low\.ring/);
  assert.deepEqual(codes(base(g).wireEach(g.r.out.send).leave(g.r.out.send.low.ring).check()), []);
});

test(".leave takes a member of a to family: anything else is S125, B004 for a family and B003 for no such member", () => {
  const g = rig();
  const rk = /** @type {any} */ (rack()("drums")).channel("kick");
  const with4 = () => base(g).part(rk).wireEach(g.r.out.send);
  for (const [what, handle] of /** @type {Array<[string, any]>} */ ([["a port", g.low.out.rang], ["an each member", rk.out.peak.kick], ["an input", g.low.in.ring]])) {
    assert.deepEqual(codes(errors(with4().leave(handle).check())), ["S125"], what);
  }
  assert.deepEqual(codes(errors(with4().leave(g.r.out.send).check())), ["B004"]);
  assert.deepEqual(codes(errors(with4().leave(g.r.out.send.low.damp).check())), ["B003"]);
  assert.deepEqual(codes(errors(with4().leave(5).check())), ["S102"]);
  assert.deepEqual(codes(errors(with4().check())), []);
});

test(".wireEach takes a to family: an each family, a port or a member is B004, a non-handle and a second call S102", () => {
  const g = rig();
  const rk = /** @type {any} */ (rack()("drums")).channel("kick");
  const with4 = () => base(g).part(rk);
  assert.deepEqual(codes(errors(with4().wireEach(rk.out.peak).check())), ["B004"]);
  assert.match(errors(with4().wireEach(rk.out.peak).check())[0].message, /each/);
  assert.deepEqual(codes(errors(with4().wireEach(g.low.out.rang).check())), ["B004"]);
  assert.deepEqual(codes(errors(with4().wireEach(g.r.out.send.low.ring).check())), ["B004"]);
  assert.deepEqual(codes(errors(with4().wireEach("r.out.send").check())), ["S102"]);
  assert.deepEqual(codes(errors(with4().wireEach(g.r.out.send).wireEach(g.r.out.send).check())), ["S102"]);
  assert.deepEqual(codes(errors(with4().wireEach(g.r.out.send, { dealy: true }).check())), ["S102"]);
  assert.deepEqual(codes(errors(with4().wireEach(g.r.out.send).check())), []);
});

test(".wireEach of a family with no member is a warning that wires nothing", () => {
  const low = /** @type {any} */ (bell()("low")), r = /** @type {any} */ (sender()("r")).instrument(low);
  const c = compose("w").part(r).part(low).wireEach(r.out.send);
  const ds = c.check();
  assert.deepEqual(codes(ds), ["S127"]);
  assert.equal(ds[0].severity, "warning");
  assert.equal(c.build().wires.length, 0);
});

test("a member that names a Program that is not a part is B003, in .wire, .wireEach and .leave", () => {
  const g = rig();
  const two = () => /** @type {any} */ (compose("w")).part(g.r).part(g.low);
  for (const c of [two().wire(g.r.out.send.feet.stomp.up, g.low.in.ring), two().wireEach(g.r.out.send), two().leave(g.r.out.send.feet.stomp.up)]) {
    const ds = errors(c.check());
    assert.deepEqual(codes(ds), ["B003"]);
    assert.match(ds[0].message, /'feet' is not a part/);
    assert.match(ds[0].fix, /\.part\(feet\)/);
  }
  // uncovered and not a part: the warning's fix says to add it
  const ds = two().wire(g.r.out.send.low.ring, g.low.in.ring).check();
  assert.deepEqual(codes(ds), ["S126"]);
  assert.match(ds[0].fix, /\.part\(feet\)/);
  // another Program of the same name is not the one the router holds
  const other = /** @type {any} */ (board()("feet")).pedal("up", { travel: 1 });
  const twin = errors(two().part(other).wireEach(g.r.out.send).check());
  assert.deepEqual(codes(twin), ["B003"]);
  assert.match(twin[0].message, /another Program than the one .r. holds/);
});

test("a member the family lacks is B003 with the members, and a family where a port is taken is B004", () => {
  const g = rig();
  const missing = errors(base(g).wire(g.r.out.send.low.rang, g.low.in.ring).leave(g.r.out.send.low.ring).leave(g.r.out.send.feet.stomp.up).check());
  assert.deepEqual(codes(missing), ["B003"]);
  assert.match(missing[0].message, /low\.ring/);
  assert.deepEqual(codes(errors(base(g).wire(g.r.out.send.low, g.low.in.ring).wireEach(g.r.out.send).check())), ["B003"]);
  const family = errors(base(g).wire(g.r.out.send, g.low.in.ring).wireEach(g.r.out.send).check());
  assert.deepEqual(codes(family), ["B004"]);
  assert.match(family[0].message, /low\.ring/);
});

test("a member wire gets the wire's usual checks: S112, S205 and S116 per member", () => {
  const g = rig();
  assert.deepEqual(codes(errors(base(g).wireEach(g.r.out.send).wire(g.r.out.send.low.ring, g.low.in.ring).wire(g.r.out.send.low.ring, g.low.in.ring).check())), ["S112"]);
  // a member's seam is the seam of the input it names, so one that lacks a field of the consumer's is S202
  assert.deepEqual(codes(errors(base(g).part(g.spare).wire(g.r.out.send.feet.stomp.up, g.spare.in.ring).leave(g.r.out.send.low.ring).check())), ["S202"]);
  // an option one member's input cannot take is refused for that member alone
  const renamed = errors(base(g).wireEach(g.r.out.send, { rename: { pitch: "pitch" } }).check());
  assert.ok(renamed.length && renamed.every((d) => d.code === "S205" && d.message.startsWith("r.out.send.feet.stomp.up")), JSON.stringify(renamed));
  const runtimes = [
    still(sender(), { out: { send: 3 } }),
    still(bell(), { out: { rang: 1 }, in: { ring: 2 } }),
    still(board(), { in: { stomp: 8, reset: 1 } }),
  ];
  const ds = errors(base(g).wireEach(g.r.out.send).check({ runtimes }));
  assert.deepEqual(codes(ds), ["S116"]);
  assert.match(ds[0].message, /r\.out\.send\.low\.ring → low\.in\.ring can hold 3/);
  assert.match(ds[0].fix, /in: \{ ring: 3 \}/);
  assert.deepEqual(codes(errors(base(g).wireEach(g.r.out.send, { overflow: "keepLast" }).check({ runtimes }))), []);
});

test("an each family is wired member by member: a layout's inputs from two typefaces, S113 for a required member no wire feeds", () => {
  const serif = /** @type {any} */ (typeface()("serif")), mono = /** @type {any} */ (typeface()("mono"));
  const page = /** @type {any} */ (layout()("sheet")).face(serif).face(mono);
  const two = () => /** @type {any} */ (compose("book")).part(serif).part(mono).part(page);
  const whole = two().wire(serif.out.height, page.in.height.serif).wire(mono.out.height, page.in.height.mono).wire(mono.out.glyph, page.in.glyphs.mono);
  assert.deepEqual(whole.check(), []);
  assert.deepEqual(whole.build().wires.map((/** @type {any} */ w) => w.toMember), [{ port: "height", member: "serif" }, { port: "height", member: "mono" }, { port: "glyphs", member: "mono" }]);
  const ds = two().wire(serif.out.height, page.in.height.serif).check();
  assert.deepEqual(codes(ds), ["S113"]);
  assert.match(ds[0].message, /sheet\.in\.height\.mono/);
  assert.deepEqual(codes(errors(whole.wire(serif.out.height, page.in.height.mono).check())), ["S112"]);
  // an each output family's member feeds a port too, with its max per member
  const rk = /** @type {any} */ (rack()("drums")).channel("kick").channel("hat");
  const th = /** @type {any} */ (theremin()("th"));
  assert.deepEqual(codes(errors(compose("w").part(rk).part(th).wire(rk.out.peak.kick, th.in.hush).check())), ["S202"]);
});

test("a Program held by a part and also a part is built once: its diagnostics are said once", () => {
  const low = /** @type {any} */ (bell()("low")).size("big");
  const r = /** @type {any} */ (sender()("r")).instrument(low).route("one", low.in.ring);
  for (const c of [compose("w").part(r).part(low).wireEach(r.out.send), compose("w").part(low).part(r).wireEach(r.out.send)]) {
    const ds = c.check();
    assert.equal(ds.filter((/** @type {any} */ d) => d.code === "B004").length, 1, JSON.stringify(codes(ds)));
    assert.match(ds[0].message, /^part 'low'/);
  }
});

test("a loop through a declared output is no cycle: its value waits on no step", () => {
  const serif = /** @type {any} */ (typeface({ ports: { out: { height: { seam: "f64", declared: () => 5, note: "x height" } }, in: { used: { seam: "Event<{ code: f64 }>", note: "a glyph used" } } } })("serif"));
  const g = /** @type {any} */ (layout({ ports: { in: { height: { each: "face", seam: "f64", default: 0, note: "x height" } }, out: { used: { seam: "Event<{ code: f64 }>", note: "a glyph used" } } } })("sheet")).face(serif);
  const c = compose("book").part(serif).part(g).wire(serif.out.height, g.in.height.serif).wire(g.out.used, serif.in.used);
  assert.deepEqual(codes(c.check()), []);
});

test("the S301 scan of a glue catches a tested member handle", () => {
  for (const text of ["if (r.out.send.low.ring) {}", "const x = a.out.send.feet.stomp.up === 1;", "r.in.cue.kick ? 1 : 2;"]) {
    assert.deepEqual(scanGlue(text, []).diagnostics.map((d) => d.code), ["S301"], text);
  }
  assert.deepEqual(scanGlue("const x = r.out.send.low.ring;", []).diagnostics, []);
});

test("a handle read by a Program that a held part holds is still S301 when that part's holder is a part too", () => {
  const q = /** @type {any} */ (bell()("q"));
  void (q.out.rang * 2);
  const mid = /** @type {any} */ (bay()("mid")).unit(q), top = /** @type {any} */ (bay()("top")).unit(mid);
  assert.deepEqual(codes(compose("w").part(mid).check()), ["S301"]);
  assert.deepEqual(codes(compose("w").part(top).part(mid).check()), ["S301"]);
});

test("the new codes are listed", () => {
  for (const code of ["S124", "S125", "S126", "S127"]) assert.ok(Object.hasOwn(COMPOSE_CODES, code), code);
});

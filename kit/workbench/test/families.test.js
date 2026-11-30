// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// Wiring port families: a member handle as a wire's end, .wireEach and .leave. A router holds two instruments of
// different languages; a layout holds two typefaces, wired member by member. Their refusals' codes and places are
// s-codes.test.js's and b-codes.test.js's.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { defineRuntime } from "../../define/index.js";
import { bell, board, rack, sender, layout, typeface, theremin, bay } from "../../define/fixtures/families.js";
import { composedOf } from "../index.js";
import { check, codes, errors, spokenInItsOwnWords, workbench } from "./helpers.js";

const demand = () => ({ demand: true });
const still = (grammar, events, clock = demand) => defineRuntime(grammar, { clock, init: () => ({ t: 0, level: 0 }), step: (s) => s, events });

/** A router "r" that names low.ring and feet.stomp.up, with the two instruments it holds. */
function rig() {
  const low = bell()("low");
  const feet = board()("feet").pedal("up", { travel: 1 });
  const r = sender()("r").instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
  const spare = bell()("spare");
  return { low, feet, r, spare };
}
/** A workbench of the rig's three parts. */
const base = (g) => workbench("w").part(g.r).part(g.low).part(g.feet).show("diagnostics");
const composed = (w) => composedOf(w.build()).composed;
const plan = (w) => composedOf(w.build()).plan;
const wiresOf = (w) => composed(w).wires.map((x) => `${x.from} → ${x.to}`);

test("a to member is a wire's end: to the input it names, or to any other that fits", () => {
  const g = rig();
  const w = base(g).part(g.spare).wire(g.r.out.send.low.ring, g.spare.in.ring).wire(g.r.out.send.feet.stomp.up, g.feet.in.stomp.up);
  assert.deepEqual(errors(check(w)), []);
  assert.deepEqual(wiresOf(w), ["r.out.send.low.ring → spare.in.ring", "r.out.send.feet.stomp.up → feet.in.stomp.up"]);
  const [a, b] = composed(w).wires;
  assert.deepEqual(a.fromMember, { port: "send", member: "low.ring" });
  assert.equal(a.toMember, undefined);
  assert.deepEqual(b.fromMember, { port: "send", member: "feet.stomp.up" });
  assert.deepEqual(b.toMember, { port: "stomp", member: "up" });
  assert.equal(b.delivery, "reliable");
  assert.equal(plan(w).length, 2);
  assert.match(plan(w)[1], /^r\.out\.send\.feet\.stomp\.up → feet\.in\.stomp\.up: /);
});

test(".wireEach wires each member to the input it names, with its options, and the plan prints each", () => {
  const g = rig();
  const w = base(g).wireEach(g.r.out.send, { delay: true });
  assert.deepEqual(errors(check(w)), []);
  assert.deepEqual(wiresOf(w), ["r.out.send.low.ring → low.in.ring", "r.out.send.feet.stomp.up → feet.in.stomp.up"]);
  assert.ok(composed(w).wires.every((x) => x.delay));
  assert.equal(plan(w).length, 2);
  assert.ok(plan(w).every((l) => /; delayed/.test(l)));
});

test(".wireEach leaves a member a .wire starts from, and one a .leave names, in every order of the calls", () => {
  const build = (order) => {
    const g = rig();
    const high = bell()("high");
    const r = g.r.instrument(high).route("three", high.in.ring);
    let w = workbench("w").part(r).part(g.low).part(g.feet).part(high).part(g.spare).show("diagnostics");
    const calls = [
      () => w.wireEach(r.out.send, { delay: true }),
      () => w.wire(r.out.send.low.ring, g.spare.in.ring),
      () => w.leave(r.out.send.high.ring),
    ];
    for (const i of order) w = calls[i]();
    assert.deepEqual(check(w).filter((d) => d.severity !== "warning"), []);
    return composed(w);
  };
  const first = build([0, 1, 2]);
  assert.deepEqual(first.wires.map((w) => `${w.from} → ${w.to} ${w.delay}`), ["r.out.send.low.ring → spare.in.ring false", "r.out.send.feet.stomp.up → feet.in.stomp.up true"]);
  for (const order of [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]]) assert.deepEqual(build(order).wires.map((w) => `${w.from} → ${w.to} ${w.delay}`), first.wires.map((w) => `${w.from} → ${w.to} ${w.delay}`), String(order));
});

test("a member no line covers is a warning that names it and the three lines; the record builds, and .leave silences it", () => {
  const g = rig();
  const w = base(g).wire(g.r.out.send.low.ring, g.low.in.ring);
  const ds = check(w);
  assert.deepEqual(codes(ds), ["S126"]);
  assert.equal(ds[0].severity, "warning");
  assert.match(ds[0].message, /r\.out\.send\.feet\.stomp\.up/);
  for (const line of [".wire(r.out.send.feet.stomp.up, feet.in.stomp.up)", ".wireEach(r.out.send)", ".leave(r.out.send.feet.stomp.up)"]) assert.ok(ds[0].tip.includes(line), `${line} in ${ds[0].tip}`);
  assert.equal(composed(w).wires.length, 1);
  const g2 = rig();
  assert.deepEqual(codes(check(base(g2).wire(g2.r.out.send.low.ring, g2.low.in.ring).leave(g2.r.out.send.feet.stomp.up))), []);
});

test("a member both wired and left is S124; each alone is accepted", () => {
  const g = rig();
  const ds = check(base(g).wireEach(g.r.out.send).wire(g.r.out.send.low.ring, g.low.in.ring).leave(g.r.out.send.low.ring));
  assert.deepEqual(codes(ds), ["S124"]);
  assert.match(ds[0].message, /r\.out\.send\.low\.ring/);
  const g2 = rig();
  assert.deepEqual(codes(check(base(g2).wireEach(g2.r.out.send).leave(g2.r.out.send.low.ring))), []);
});

test(".leave takes a member of a to family: a port, an each member or an input is S125, a family B004, a missing member B003", () => {
  const left = (pick) => {
    const g = rig();
    const rk = rack()("drums").channel("kick");
    return codes(errors(check(base(g).part(rk).wireEach(g.r.out.send).leave(pick(g, rk)))));
  };
  assert.deepEqual(left((g) => g.low.out.rang), ["S125"], "a port");
  assert.deepEqual(left((g, rk) => rk.out.peak.kick), ["S125"], "an each member");
  assert.deepEqual(left((g) => g.low.in.ring), ["B004"], "an input is the wrong kind of handle");
  assert.deepEqual(left((g) => g.r.out.send), ["B004"]);
  assert.deepEqual(left((g) => g.r.out.send.low.damp), ["B003"]);
  assert.deepEqual(left(() => 5), ["B004"]);
});

test(".wireEach takes a to family: an each family, a port or a member is B004, as is a non-handle or a bad option; a second call is S102", () => {
  const each = (call) => {
    const g = rig();
    const rk = rack()("drums").channel("kick");
    return errors(check(call(base(g).part(rk), g, rk)));
  };
  assert.deepEqual(codes(each((w, g, rk) => w.wireEach(rk.out.peak))), ["B004"]);
  assert.match(each((w, g, rk) => w.wireEach(rk.out.peak))[0].message, /each/);
  assert.deepEqual(codes(each((w, g) => w.wireEach(g.low.out.rang))), ["B004"]);
  assert.deepEqual(codes(each((w, g) => w.wireEach(g.r.out.send.low.ring))), ["B004"]);
  assert.deepEqual(codes(each((w) => w.wireEach("r.out.send"))), ["B004"]);
  assert.deepEqual(codes(each((w, g) => w.wireEach(g.r.out.send).wireEach(g.r.out.send))), ["S102"]);
  assert.deepEqual(codes(each((w, g) => w.wireEach(g.r.out.send, { dealy: true }))), ["B004"]);
  assert.deepEqual(codes(each((w, g) => w.wireEach(g.r.out.send))), []);
});

test(".wireEach of a family with no member is a warning that wires nothing", () => {
  const low = bell()("low"), r = sender()("r").instrument(low);
  const w = workbench("w").part(r).part(low).wireEach(r.out.send).show("diagnostics");
  const ds = check(w);
  assert.deepEqual(codes(ds), ["S127"]);
  assert.equal(ds[0].severity, "warning");
  assert.equal(composed(w).wires.length, 0);
});

test("a member that names a Program that is not a part is B003, and an uncovered one's fix says to add it", () => {
  const g = rig();
  const two = () => workbench("w").part(g.r).part(g.low).show("diagnostics");
  const ds = errors(check(two().wireEach(g.r.out.send)));
  assert.deepEqual(codes(ds), ["B003"]);
  assert.match(ds[0].message, /'feet' is not a part/);
  assert.match(ds[0].tip, /\.part\(feet\)/);
  const uncovered = check(two().wire(g.r.out.send.low.ring, g.low.in.ring));
  assert.deepEqual(codes(uncovered), ["S126"]);
  assert.match(uncovered[0].tip, /\.part\(feet\)/);
});

test("a member the family lacks is B003 with the members, and a family where a port is taken is B004", () => {
  const wired = (call) => { const g = rig(); return errors(check(call(base(g), g))); };
  const missing = wired((w, g) => w.wire(g.r.out.send.low.rang, g.low.in.ring).leave(g.r.out.send.low.ring).leave(g.r.out.send.feet.stomp.up));
  assert.deepEqual(codes(missing), ["B003"]);
  assert.match(`${missing[0].message} ${missing[0].tip}`, /low\.ring/);
  assert.deepEqual(codes(wired((w, g) => w.wire(g.r.out.send.low, g.low.in.ring).wireEach(g.r.out.send))), ["B003"]);
  const family = wired((w, g) => w.wire(g.r.out.send, g.low.in.ring).wireEach(g.r.out.send));
  assert.deepEqual(codes(family), ["B004"]);
  assert.match(`${family[0].message} ${family[0].tip}`, /low\.ring/);
});

test("a member wire gets the wire's usual checks: S112, S202, S205 and S116 per member", () => {
  const wired = (call) => { const g = rig(); return errors(check(call(base(g), g))); };
  assert.deepEqual(codes(wired((w, g) => w.wireEach(g.r.out.send).wire(g.r.out.send.low.ring, g.low.in.ring).wire(g.r.out.send.low.ring, g.low.in.ring))), ["S112"]);
  // a member's seam is the seam of the input it names, so one that lacks a field of the consumer's is S202
  assert.deepEqual(codes(wired((w, g) => w.part(g.spare).wire(g.r.out.send.feet.stomp.up, g.spare.in.ring).leave(g.r.out.send.low.ring))), ["S202"]);
  // an option one member's input cannot take is refused for that member alone
  const renamed = wired((w, g) => w.wireEach(g.r.out.send, { rename: { pitch: "pitch" } }));
  assert.ok(renamed.length && renamed.every((d) => d.code === "S205" && d.message.startsWith("r.out.send.feet.stomp.up")), JSON.stringify(renamed));
  const sized = (opts) => {
    const senders = sender(), bells = bell(), boards = board();
    still(senders, { out: { send: 3 } });
    still(bells, { out: { rang: 1 }, in: { ring: 2 } });
    still(boards, { in: { stomp: 8, reset: 1 } });
    const low = bells("low"), feet = boards("feet").pedal("up", { travel: 1 });
    const r = senders("r").instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
    return errors(check(base({ r, low, feet }).wireEach(r.out.send, opts)));
  };
  const ds = sized();
  assert.deepEqual(codes(ds), ["S116"]);
  assert.match(ds[0].message, /r\.out\.send\.low\.ring → low\.in\.ring can hold 3/);
  assert.match(ds[0].tip, /in: \{ ring: 3 \}/);
  assert.deepEqual(codes(sized({ overflow: "keepLast" })), []);
});

test("an each family is wired member by member: a layout's inputs from two typefaces, S113 for a required member no wire feeds", () => {
  const serif = typeface()("serif"), mono = typeface()("mono");
  const page = layout()("sheet").face(serif).face(mono);
  const two = () => workbench("book").part(serif).part(mono).part(page).show("diagnostics");
  const whole = () => two().wire(serif.out.height, page.in.height.serif).wire(mono.out.height, page.in.height.mono).wire(mono.out.glyph, page.in.glyphs.mono);
  assert.deepEqual(check(whole()), []);
  assert.deepEqual(composed(whole()).wires.map((w) => w.toMember), [{ port: "height", member: "serif" }, { port: "height", member: "mono" }, { port: "glyphs", member: "mono" }]);
  const ds = check(two().wire(serif.out.height, page.in.height.serif));
  assert.deepEqual(codes(ds), ["S113"]);
  assert.match(ds[0].message, /sheet\.in\.height\.mono/);
  assert.deepEqual(codes(errors(check(whole().wire(serif.out.height, page.in.height.mono)))), ["S112"]);
  // an each output family's member feeds a port too, with its max per member
  const rk = rack()("drums").channel("kick").channel("hat");
  const th = theremin()("th");
  assert.deepEqual(codes(errors(check(workbench("w").part(rk).part(th).wire(rk.out.peak.kick, th.in.hush).show("diagnostics")))), ["S202"]);
});

test("a Program held by a part and also a part is built once: its diagnostics are said once", () => {
  const low = bell()("low").size("big");
  const r = sender()("r").instrument(low).route("one", low.in.ring);
  for (const w of [workbench("w").part(r).part(low).wireEach(r.out.send), workbench("w").part(low).part(r).wireEach(r.out.send)]) {
    const ds = check(w.show("diagnostics"));
    assert.equal(ds.filter((d) => d.code === "B004").length, 1, JSON.stringify(codes(ds)));
  }
});

test("a loop through a declared output is no cycle: its value waits on no step", () => {
  const serif = typeface({ ports: { out: { height: { seam: "f64", declared: () => 5, note: "x height" } }, in: { used: { seam: "Event<{ code: f64 }>", note: "a glyph used" } } } })("serif");
  const g = layout({ ports: { in: { height: { each: "face", seam: "f64", default: 0, note: "x height" } }, out: { used: { seam: "Event<{ code: f64 }>", note: "a glyph used" } } } })("sheet").face(serif);
  assert.deepEqual(codes(check(workbench("book").part(serif).part(g).wire(serif.out.height, g.in.height.serif).wire(g.out.used, serif.in.used).show("diagnostics"))), []);
});

test("a handle read by a Program that a held part holds is still S301 when that part's holder is a part too", () => {
  const q = bell()("q");
  void (q.out.rang * 2);
  const mid = bay()("mid").unit(q), top = bay()("top").unit(mid);
  assert.deepEqual(codes(check(workbench("w").part(mid).show("diagnostics"))), ["S301"]);
  assert.deepEqual(codes(check(workbench("w").part(top).part(mid).show("diagnostics"))), ["S301"]);
});

after(spokenInItsOwnWords);

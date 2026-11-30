// Member handles and family handles: when a member exists, what a place takes of the two, that neither is a value,
// and what a check reads of a held Program's families and declared outputs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, scanHandleTests, seamProblem } from "../index.js";
import { rack, board, sender, bay, bell, theremin } from "../fixtures/families.js";

/** @param {any} b @returns {any[]} */
const errors = (b) => b.check().filter((/** @type {any} */ d) => d.severity === "error");
/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
const feet = () => /** @type {any} */ (board()("feet")).pedal("heel", { travel: 1 }).pedal("toe", { travel: 2 });
const drums = () => /** @type {any} */ (rack()("drums")).channel("kick").channel("hat");
/** A bay holding the Program, then these calls. @param {any} held @param {(b: any, held: any) => any} f */
const patch = (held, f, checks = {}) => f(/** @type {any} */ (bay(checks)("patch")).unit(held), held);

// ---- member handles ----

test("a member handle exists once the name is declared, and its record form carries the member", () => {
  const r = drums();
  const made = patch(r, (b) => b.meter(r.out.peak.hat).knob(r.in.level.kick).tap(r.in.cue.hat));
  assert.deepEqual(errors(made), []);
  const record = made.build();
  assert.deepEqual(record.meter, [{ part: "drums", side: "out", name: "peak", member: "hat" }]);
  assert.deepEqual(record.knob, [{ part: "drums", side: "in", name: "level", member: "kick" }]);
});

test("a member of a held Program may be taken before the holder holds it", () => {
  const r = drums();
  const handle = r.out.peak.kick;
  assert.deepEqual(errors(/** @type {any} */ (bay()("patch")).meter(handle).unit(r)), []);
});

test("a misspelled member is B003 with a did-you-mean and the members there are", () => {
  const r = drums();
  const ds = errors(patch(r, (b) => b.meter(r.out.peak.hatt)));
  assert.deepEqual(codes(ds), ["B003"]);
  assert.match(ds[0].message, /drums\.out\.peak has no member 'hatt'.*did you mean 'hat'/is);
  assert.match(ds[0].tip, /drums\.out\.peak\.kick, drums\.out\.peak\.hat/);
});

test("a member taken before its name is declared is B003, whether the name follows or not", () => {
  const r = /** @type {any} */ (rack()("drums"));
  const early = r.out.peak.kick;
  const none = errors(patch(r, (b) => b.meter(early)));
  assert.deepEqual(codes(none), ["B003"]);
  assert.match(none[0].message, /no member 'kick'/);
  r.channel("kick");
  const late = errors(patch(r, (b) => b.meter(early)));
  assert.deepEqual(codes(late), ["B003"]);
  assert.match(late[0].message, /before/);
  assert.deepEqual(errors(patch(r, (b) => b.meter(r.out.peak.kick))), []);
});

test("a member of another kind than the place takes is B003, as a port is", () => {
  const r = drums();
  const ds = errors(patch(r, (b) => b.knob(r.in.cue.kick)));
  assert.deepEqual(codes(ds), ["B003"]);
  assert.match(ds[0].message, /an Event input/);
});

test("a family where a port is taken is B004, naming the members", () => {
  const r = drums();
  const ds = errors(patch(r, (b) => b.meter(r.out.peak)));
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /drums\.out\.peak is a family.*kick, hat/);
  const none = errors(patch(rack()("empty"), (b, e) => b.meter(e.out.peak)));
  assert.deepEqual(codes(none), ["B004"]);
  assert.match(none[0].message, /has no member yet/);
});

test("a family place takes a family, and neither a member nor a port", () => {
  const r = drums();
  const made = patch(r, (b) => b.all(r.out.peak).all(r.in.level).allEvents(r.in.cue));
  assert.deepEqual(errors(made), []);
  assert.deepEqual(made.build().all[0], { part: "drums", side: "out", name: "peak", family: true });
  const member = errors(patch(r, (b) => b.all(r.out.peak.hat)));
  assert.deepEqual(codes(member), ["B004"]);
  assert.match(member[0].message, /takes a family/);
  assert.deepEqual(codes(errors(patch(r, (b) => b.all(r.in.master)))), ["B004"]);
  const kind = errors(patch(r, (b) => b.allEvents(r.in.level)));
  assert.deepEqual(codes(kind), ["B003"]);
});

test("a oneOf of a member handle and a family handle takes each by what it is", () => {
  const r = drums();
  const made = patch(r, (b) => b.pick(r.out.peak.kick).pick(r.out.peak));
  assert.deepEqual(errors(made), []);
  assert.deepEqual(made.build().pick, [{ part: "drums", side: "out", name: "peak", member: "kick" }, { part: "drums", side: "out", name: "peak", family: true }]);
});

test("a member named like a property of a handle is still the member", () => {
  const r = /** @type {any} */ (rack()("drums")).channel("name").channel("part").channel("seam").channel("toString");
  const made = patch(r, (b) => b.meter(r.out.peak.name).meter(r.out.peak.part).meter(r.out.peak.seam).meter(r.out.peak.toString));
  assert.deepEqual(errors(made), []);
  assert.deepEqual(made.build().meter.map((/** @type {any} */ h) => h.member), ["name", "part", "seam", "toString"]);
});

test("an input family of a held Program, and a to member through it, are named member by member", () => {
  const s = sender(), f = feet();
  const made = /** @type {any} */ (s("s")).instrument(f).route("a", f.in.stomp.heel);
  assert.deepEqual(errors(made), []);
  assert.deepEqual(made.build().route.a, { part: "feet", side: "in", name: "stomp", member: "heel" });
  const holder = /** @type {any} */ (bay()("patch")).unit(made).meter(made.out.send.feet.stomp.heel);
  assert.deepEqual(errors(holder), []);
  assert.deepEqual(holder.build().meter[0], { part: "s", side: "out", name: "send", member: "feet.stomp.heel" });
});

// ---- to members ----

test("a to member exists once the Program has named the input, and not before or misspelled", () => {
  const low = /** @type {any} */ (bell()("low"));
  const s = /** @type {any} */ (sender()("s")).instrument(low);
  const early = s.out.send.low.ring;
  s.route("one", low.in.ring);
  const holder = (/** @type {any} */ h) => errors(/** @type {any} */ (bay()("patch")).unit(s).meter(h));
  assert.deepEqual(holder(s.out.send.low.ring), []);
  assert.deepEqual(codes(holder(early)), ["B003"]);
  const wrong = holder(s.out.send.low.rnig);
  assert.deepEqual(codes(wrong), ["B003"]);
  assert.match(wrong[0].message, /did you mean 'low\.ring'/i);
  assert.deepEqual(codes(holder(s.out.send.lwo.ring)), ["B003"]);
  assert.deepEqual(codes(holder(s.out.send.low)), ["B003"]);
});

test("a to member's input must have no field tagged with a frame of its own (B022); the kit's s is every package's", () => {
  const t = /** @type {any} */ (theremin()("air"));
  assert.deepEqual(errors(/** @type {any} */ (sender()("s")).instrument(t).route("quiet", t.in.hush)), []);
  const ds = errors(/** @type {any} */ (sender()("s")).instrument(t).route("move", t.in.glide));
  assert.deepEqual(codes(ds), ["B022"]);
  assert.match(ds[0].message, /air\.in\.glide.*frame 'hz'/s);
  // a language with no to output names the same input
  assert.deepEqual(errors(/** @type {any} */ (bay()("patch")).unit(t).tap(t.in.glide)), []);
});

// ---- not a value ----

test("a member handle and a family handle refuse being read as a value", () => {
  const read = (/** @type {(r: any) => unknown} */ f) => {
    const r = drums();
    const made = /** @type {any} */ (bay()("patch")).unit(r);
    f(r);
    return errors(made);
  };
  assert.deepEqual(codes(read(() => 0)), []);
  assert.deepEqual(codes(read((r) => `${r.out.peak}`)), ["S301"]);
  assert.deepEqual(codes(read((r) => r.out.peak.kick * 2)), ["S301"]);
  const r = drums();
  const made = /** @type {any} */ (bay()("patch")).unit(r).meter(r.out.peak.kick);
  const n = r.out.peak.kick * 2;
  assert.ok(Number.isNaN(n));
  assert.match(errors(made).map((d) => d.message).join(), /drums\.out\.peak\.kick is read as a value/);
  assert.throws(() => r.out.peak.kick.loudness, /drums\.out\.peak\.kick\.loudness.*not a value/);
});

test("a to member handle refuses being read as a value", () => {
  const low = /** @type {any} */ (bell()("low"));
  const s = /** @type {any} */ (sender()("s")).instrument(low).route("one", low.in.ring);
  assert.throws(() => s.out.send.low.ring.pitch, /not a value/);
  const holder = /** @type {any} */ (bay()("patch")).unit(s);
  assert.ok(Number.isNaN(Number(s.out.send.low.ring)));
  assert.ok(Number.isNaN(Number(s.out.send.low)));
  assert.deepEqual(codes(errors(holder)), ["S301", "S301"], "the holder says the held Program's reads");
  assert.deepEqual(codes(errors(s)), ["S301", "S301"]);
});

test("scanHandleTests catches a member handle that is only tested or compared", () => {
  const text = "const a = 1;\nif (drums.out.peak.kick) {}\nif (s.out.send.low.ring === 1) {}\nif (s.in.x.feet.stomp.heel) {}\nconst b = drums.out.peak.kick;\n";
  assert.deepEqual(scanHandleTests(text, "<file>").map((d) => d.loc.start.line), [2, 3, 4]);
});

test("a file that returns a Program builds with a member of a held one", () => {
  const made = run(() => {
    const r = drums();
    return /** @type {any} */ (bay()("patch")).unit(r).meter(r.out.peak.hat);
  });
  assert.deepEqual(/** @type {any} */ (made).record.meter[0].member, "hat");
  const bad = /** @type {any} */ (run(() => { const r = drums(); return /** @type {any} */ (bay()("patch")).unit(r).meter(r.out.peak.snare); }));
  assert.deepEqual([bad.record, codes(bad.diagnostics)], [null, ["B003"]]);
});

// ---- ctx.programs ----

/** What a root check of a bay holding `held` sees. @param {any} held */
function seen(held) {
  /** @type {any} */
  let programs;
  const made = /** @type {any} */ (bay({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { programs = ctx.programs; } })("patch")).unit(held);
  assert.deepEqual(errors(made), []);
  return programs;
}

test("ctx.programs gives a family with its members as ports", () => {
  const p = seen(drums()).drums;
  assert.deepEqual(Object.keys(p.out), ["peak"]);
  assert.deepEqual(Object.keys(p.in), ["master", "cue", "level"]);
  assert.deepEqual({ family: p.out.peak.family, of: p.out.peak.of, note: p.out.peak.note }, { family: "each", of: "channel", note: "a peak on this channel" });
  assert.deepEqual(Object.keys(p.out.peak.members), ["kick", "hat"]);
  assert.equal(p.out.peak.members.kick.seam, "Event<{ db: f64 }>");
  assert.equal(p.out.peak.members.kick.kind, "event");
  assert.equal(p.out.peak.members.kick.fields.db.type, "f64");
  assert.deepEqual([p.in.level.members.hat.default, p.in.level.members.hat.required], [1, false]);
  assert.equal(p.in.cue.members.hat.delivery.keepLast, 4);
  assert.equal(seamProblem(p.in.cue.members.hat, {}), null);
  assert.deepEqual(Object.keys(seen(rack()("empty")).empty.out.peak.members), []);
});

test("ctx.programs gives a to member the seam and fields of the input it names, and its `to`", () => {
  const low = /** @type {any} */ (bell()("low")), f = feet();
  const s = /** @type {any} */ (sender()("s")).instrument(low).instrument(f).route("one", low.in.ring).route("two", f.in.stomp.toe);
  const p = seen(s).s;
  const send = p.out.send;
  assert.deepEqual({ family: send.family, of: send.of, note: send.note }, { family: "to", of: "instrument", note: "what one route sends" });
  assert.deepEqual(Object.keys(send.members), ["low.ring", "feet.stomp.toe"]);
  const ring = send.members["low.ring"];
  assert.equal(ring.seam, "Event<{ pitch: f64, velocity: f64 = 1 }>");
  assert.deepEqual([ring.kind, ring.note, ring.fields.velocity.default], ["event", "what one route sends", 1]);
  assert.deepEqual({ ...ring.to }, { part: "low", side: "in", name: "ring" });
  assert.deepEqual({ ...send.members["feet.stomp.toe"].to }, { part: "feet", side: "in", name: "stomp", member: "toe" });
  assert.equal(send.members["feet.stomp.toe"].fields.hold.type, "bool");
  assert.ok(!("required" in ring));
});

test("ctx.programs gives a declared output's value", () => {
  const p = seen(feet()).feet;
  assert.deepEqual([...p.out.names.value], ["heel", "toe"]);
  assert.equal(p.out.size.value.count, 2);
  assert.equal(p.out.size.value.first, "heel");
  assert.equal(p.out.names.kind, "value");
});

test("D037: a member the family lacks, and .value of an output that is not declared", () => {
  const reads = (/** @type {any} */ held, /** @type {(programs: any) => unknown} */ f) => errors(/** @type {any} */ (bay({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { f(ctx.programs); } })("patch")).unit(held));
  assert.deepEqual(reads(drums(), (p) => p.drums.out.peak.members.kick), []);
  const member = reads(drums(), (p) => p.drums.out.peak.members.snare);
  assert.deepEqual(codes(member), ["D037"]);
  assert.match(member[0].message, /kick, hat/);
  const low = /** @type {any} */ (bell()("low"));
  assert.deepEqual(codes(reads(low, (p) => p.low.out.rang.value)), ["D037"]);
  assert.deepEqual(reads(low, (p) => "value" in p.low.out.rang), []);
  assert.deepEqual(codes(reads(feet(), (p) => p.feet.out.size.value.last)), ["D037"]);
  assert.deepEqual(codes(reads(drums(), (p) => p.drums.out.peak.fields)), ["D037"]);
});

test("a holder is not judged by a held Program whose declared output fails to lower", () => {
  let ran = 0;
  const made = /** @type {any} */ (bay({ check: () => { ran++; } })("patch")).unit(/** @type {any} */ (board({ names: () => 3 })("feet")));
  assert.deepEqual(codes(errors(made)), ["D027"]);
  assert.equal(ran, 0);
});

test("a slot's check reads a declared output of the Program its call names, as it is finally", () => {
  /** @type {string[][]} */
  const read = [];
  const f = /** @type {any} */ (board()("feet")).pedal("heel", { travel: 1 });
  const made = /** @type {any} */ (bay({ tap: (/** @type {any} */ _, /** @type {any} */ ctx) => { read.push([...ctx.programs.feet.out.names.value]); } })("patch")).unit(f).tap(f.in.reset);
  f.pedal("toe", { travel: 1 });
  assert.deepEqual(errors(made), []);
  assert.deepEqual(read, [["heel", "toe"]]);
});

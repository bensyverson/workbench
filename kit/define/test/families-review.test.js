// Review of 4af8281 (port families, declared outputs, member handles): red probes, skipped. Each asserts what should
// hold and fails today; it is the red test of the fix that files it (leaf kNNhEd's review).
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineGrammar, defineRuntime, name, data, run, scanHandleTests } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { rack, board, sender, bay, bell, dialectOf, RACK_PORTS } from "../fixtures/families.js";

/** @param {any} b @returns {any[]} */
const errors = (b) => b.check().filter((/** @type {any} */ d) => d.severity === "error");
/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
const drums = () => /** @type {any} */ (rack()("drums")).channel("kick").channel("hat");

// ---- kit/workbench handed a family Dialect's handles ----

test("workbench: a member handle on .wire is a diagnostic, not a TypeError", () => {
  const r = drums(), b = /** @type {any} */ (bell()("low"));
  // today: TypeError "Cannot read properties of undefined (reading 'seam')"
  assert.doesNotThrow(() => workbench("w").part(r).part(b).wire(r.out.peak.kick, b.in.ring).show("state").check());
  assert.doesNotThrow(() => workbench("w").part(r).part(b).wire(b.out.rang, r.in.cue.kick).show("state").check());
});

test("workbench: a family on .wire or .edge is not called a part outside the composition, nor an S301 of the user's", () => {
  const r = drums(), b = /** @type {any} */ (bell()("low"));
  const ds = workbench("w").part(r).part(b).wire(r.out.peak, b.in.ring).show("state").check();
  // once: a diagnostic calling it a handle of a part not composed, and S301 "drums.out.peak.part is read as a value"
  assert.ok(!ds.some((/** @type {any} */ d) => d.code === "S301"), JSON.stringify(ds.map((/** @type {any} */ d) => d.message)));
  assert.ok(!ds.some((/** @type {any} */ d) => /not in the composition/.test(d.message)));
  // the workbench's word for a handle of a Program that is no part is B003; a family is the wrong kind of handle
  assert.deepEqual(codes(ds), ["B004"]);
  const frames = workbench("w").part(r).edge(r.out.peak, r.out.peak, "fit").show("state").check();
  assert.ok(!frames.some((/** @type {any} */ d) => d.code === "S301"));
});

test("workbench: a family in the page tree is refused with no NaN in its message and no S301 the kit caused", () => {
  const r = drums();
  const ds = workbench("w").part(r).show({ stack: [r.out.peak, r.out.peak.kick] }).check();
  // today: "drums.out.peak is an NaNput, not a view" and S301 "drums.out.peak.side is read as a value"
  assert.ok(!ds.some((/** @type {any} */ d) => /NaN/.test(d.message)), JSON.stringify(ds.map((/** @type {any} */ d) => d.message)));
  assert.ok(!ds.some((/** @type {any} */ d) => d.code === "S301"));
});

test("workbench: a required member of an input family that no wire feeds is S113", () => {
  const ports = RACK_PORTS();
  ports.in.level = /** @type {any} */ ({ each: "channel", seam: "f64", required: true, note: "this channel's level" });
  const ds = workbench("w").part(/** @type {any} */ (rack({ ports })("d")).channel("kick")).show("state").check();
  // once: [] (the check saw no member)
  assert.deepEqual(codes(ds), ["S113"]);
});

test("defineRuntime takes a per-step max for an Event family", () => {
  // today: D033 "the rack Dialect has no output 'peak'", so no runtime of a family Dialect can push to a member
  const decl = { clock: () => ({ tick: 1 }), init: () => ({ t: 0, level: 0 }), step: (/** @type {any} */ s) => s };
  // cue keeps the last 4 records, so its max is at least 4, as for a port
  assert.doesNotThrow(() => defineRuntime(rack(), { ...decl, events: { out: { peak: 2 }, in: { cue: 4 } } }));
  assert.throws(() => defineRuntime(rack(), { ...decl, events: { out: { peak: 2 }, in: { cue: 2 } } }), /D033[\s\S]*keeps the last 4/);
  assert.throws(() => defineRuntime(rack(), { ...decl, events: { out: {}, in: { cue: 4 } } }), /D033[\s\S]*'peak' needs its max/);
});

// ---- kit/define ----

test.skip("a to family's chain past a member is refused as a property read, whether or not the member exists yet", () => {
  const low = /** @type {any} */ (bell()("low"));
  const s = /** @type {any} */ (sender()("s")).instrument(low);
  // an each family's unknown member throws on the next read (drums.out.peak.snare.x); a to family's does not
  assert.throws(() => s.out.send.low.ring.pitch, /S301|not a value/);
  assert.throws(() => s.out.send.lwo.ring.pitch.x, /S301|not a value/);
});

test.skip("a to member of a held Program named then, toString or toJSON can be named", () => {
  for (const part of ["then", "toString", "toJSON"]) {
    const b = /** @type {any} */ (bell()(part));
    const s = /** @type {any} */ (sender()("s")).instrument(b).route("r", b.in.ring);
    assert.deepEqual(errors(s), []);
    // today: s.out.send.then is undefined, s.out.send.toString a function, so the member is unreachable
    assert.equal(typeof s.out.send[part], "object", part);
    assert.deepEqual(errors(/** @type {any} */ (bay()("p")).unit(s).meter(s.out.send[part].ring)), [], part);
  }
});

test.skip("a declared list with keys beyond its items does not fit its seam, and the extras never reach a holder", () => {
  const f = /** @type {any} */ (board({ names: (/** @type {any} */ r) => Object.assign(["a"], { rec: r }) })("feet")).pedal("heel", { travel: 1 });
  /** @type {unknown} */
  let leaked;
  const holder = /** @type {any} */ (bay({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { const v = ctx.programs.feet.out.names.value; leaked = "rec" in v ? v.rec : null; } })("patch")).unit(f);
  // today: no diagnostic, and the holder reads a copy of the held record at .value.rec
  assert.deepEqual(codes(errors(holder)), ["D027"]);
  assert.equal(leaked, undefined);
});

test.skip("a Dialect with no families lowers to the seams it did at d996e83", () => {
  const g = defineGrammar(dialectOf("plain", { ports: { out: { rang: { seam: "Event<{ pitch: f64 }>", note: "a strike" } } } }), { root: "plain", constructs: { plain: { opens: [name()], slots: {} } } });
  const lowered = /** @type {any} */ (g).lower(/** @type {any} */ (g("p")).build());
  // today: ["extents", "edges", "outputs", "declared", "families"]
  assert.deepEqual(Object.keys(lowered.seams), ["extents", "edges", "outputs"]);
});

test.skip("a one-Program file's B003 for a param read before its language opens says what d996e83 said", () => {
  const np = defineGrammar(dialectOf("np"), { root: "np", constructs: { np: { opens: [name()], slots: { size: { kind: "decl", args: [data("number")] } } } } });
  const before = /** @type {any} */ (run((/** @type {any} */ $) => { const n = $.count; return /** @type {any} */ (np("x")).size(n); }));
  // today: "build-time code reads the param 'count' before the Program declares it", tip "open the Program and declare it first …"
  assert.match(before.diagnostics[0].message, /the np language has no params/);
  const after = /** @type {any} */ (run((/** @type {any} */ $) => { const p = /** @type {any} */ (np("x")); return p.size($.count); }));
  // today the tip adds "; or, if the file returns another Program that declares 'count', …" to a file that opens one
  assert.doesNotMatch(after.diagnostics[0].tip, /another Program/);
});

test.skip("the extended scanHandleTests leaves a chain through .in longer than any input member's", () => {
  // an input's handle is <part>.in.<port>.<member> at most (no to family on an input), yet the scan takes up to four
  // names past .in as past .out: each 0 at d996e83, 1 today
  for (const text of ["if (a.b.in.c.d.e) {}", "if (cfg.in.range.lo.n === 1) {}"]) assert.deepEqual(scanHandleTests(text, "<f>"), [], text);
});

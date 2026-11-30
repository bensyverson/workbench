// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// What the language's shapes and handles refuse, where a retired S code once stood (S101, S103, S104, most of
// S102, S111 for a part's member, most of S122): the B code, at the author's line, with a fix in this language's words.
// And a workbench file through kit/define's run.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { run } from "../../define/index.js";
import { bell, board, rack, sender } from "../../define/fixtures/families.js";
import { tone, drum, router } from "../../define/fixtures/holders.js";
import { page, composedOf, isWorkbench } from "../index.js";
import { seen, check, codes, errors, here, one, tiny, port, out, spokenInItsOwnWords, workbench } from "./helpers.js";

const A = tiny("prod", { out: { o: out("f64") } });
const B = tiny("cons", { in: { i: port("f64") } });
const two = () => ({ a: A("a"), b: B("b") });
/** The workbench of `a` and `b`, not yet shown. */
const start = ({ a, b }) => workbench("t").part(a).part(b);

/** One call on a fresh workbench of two parts: its one diagnostic, at the call. */
function refused(code, call, ...says) {
  const p = two();
  const w = start(p).show(p.a).wire(p.a.out.o, p.b.in.i);
  const line = here(); const x = call(w, p);
  return one(check(x), code, null, ...says).loc.start.line > 0 && line;
}
/** As `refused`, for a call whose line is the test's own. */
const at = (code, line, w, ...says) => one(check(w), code, line, ...says);

test("two parts of one name, and a Program handed to .part twice, are B002", () => {
  const { a } = two(), twin = B("a");
  const w = workbench("t").part(a).show(a);
  let line = here(); const x = w.part(twin);
  at("B002", line, x, /'a'/);
  const v = workbench("t").part(a).show(a);
  line = here(); const y = v.part(a);
  at("B002", line, y);
});

test("a non-Program to .part, text where a handle goes and a malformed option are B004, at the call", () => {
  const { a, b } = two();
  let line = here(); const w = workbench("t").part("a").part(a).show(a);
  at("B004", line, w, /expected a Program/);
  let v = start({ a, b });
  line = here(); const x = v.wire("a.out.o", b.in.i).show(a);
  one(errors(check(x)).slice(0, 1), "B004", line, /a\.out\.o/);
  v = start({ a, b });
  line = here(); const y = v.wire(a.out.o, "b.in.i").show(a);
  one(errors(check(y)).filter((d) => d.code === "B004"), "B004", line, /write the handle, not text: b\.in\.i/);
  for (const opts of [{ dealy: true }, { delay: 1 }, { overflow: "drop" }, { set: { kind: {} } }, { rename: 3 }, "delay"]) {
    v = start({ a, b });
    line = here(); const z = v.wire(a.out.o, b.in.i, opts).show(a);
    at("B004", line, z);
  }
});

test("a name that is not an identifier is B004 at the part's own opening", () => {
  const line = here(); const w = workbench("t").part(A("a.b"));
  assert.ok(check(w).some((d) => d.code === "B004" && d.loc.start.line === line));
});

test("the wrong kind of handle, in a wire, an edge or the tree, is B004", () => {
  refused("B004", (w, { a }) => w.edge(a.out.o, a.frame.px, "fit"), /an? out handle/);
  const { a, b } = two();
  let line = here(); const w = start({ a, b }).wire(b.in.i, b.in.i).show(a);
  one(check(w), "B004", line, /an? in handle/);
  line = here(); const v = start({ a, b }).wire(a.out.o, b.in.i).show(a.out.o);
  one(check(v).filter((d) => d.severity === "error"), "B004", line);
});

test("a malformed edge is B004: a key or a word an edge does not take", () => {
  for (const edge of [{ scale: 1, rotate: 2 }, { offset: 0 }, { scale: 1, anchor: "left" }, { scale: 1, anchor: { from: "min" } }, "cover", { scale: "2" }]) {
    const { a, b } = two();
    const w = start({ a, b }).wire(a.out.o, b.in.i);
    const line = here(); const x = w.edge(a.frame.px, b.frame.px, edge).show(a);
    at("B004", line, x);
  }
});

test("a handle of a Program not handed to .part is B003", () => {
  const { a, b } = two();
  const w = workbench("t").part(a).show(a);
  const line = here(); const x = w.wire(a.out.o, b.in.i);
  at("B003", line, x, /holds no part 'b'/, /\.part\(b\)/);
});

test("a port, frame, param or view a part lacks is B003, with a did-you-mean and what it has", () => {
  refused("B003", (w, { a, b }) => w.wire(a.out.p, b.in.i), /a has no output 'p'/, /name one of a's outputs: o/);
  refused("B003", (w, { a, b }) => w.wire(a.out.o, b.in.j), /Did you mean 'i'/);
  refused("B003", (w, { a, b }) => w.edge(a.frame.px, b.frame.py, "fit"), /b has no frame 'py'/);
  refused("B003", (w, { a, b }) => w.wire(a.out.o, b.param.gain), /b has no param 'gain'/);
  const { a } = two();
  const line = here(); const w = workbench("t").part(a).show(a.view.face);
  one(check(w), "B003", line, /no UI is defined/);
});

test("a second .show or .clock is B006, no .show is B005, and .clock of no source is B004", () => {
  const { a } = two();
  let w = workbench("t").part(a).show(a);
  let line = here(); const x = w.show(a);
  at("B006", line, x);
  w = workbench("t").part(a).clock("none").show(a);
  line = here(); const y = w.clock("none");
  at("B006", line, y);
  line = here(); const z = workbench("t").part(a);
  at("B005", line, z, /add \.show\(/);
  w = workbench("t").part(a);
  line = here(); const v = w.clock("wall").show(a);
  at("B004", line, v, /"display", "none", "audio"/);
});

test(".part(page) is B004: the page is a word of the language, not a part", () => {
  const { a } = two();
  const line = here(); const w = workbench("t").part(page).part(a).show(a);
  at("B004", line, w, /expected a Program/);
});

test("port families: a family where a port goes, no such member, an each family and an input handed to .leave", () => {
  const low = bell()("low"), feet = board()("feet").pedal("up", { travel: 1 }), rk = rack()("drums").channel("kick");
  const r = sender()("r").instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
  const fresh = () => workbench("t").part(r).part(low).part(feet).part(rk).wireEach(r.out.send);
  let w = fresh();
  let line = here(); const x = w.wire(r.out.send, low.in.ring).show(r);
  one(errors(check(x)), "B004", line, /low\.ring/);
  w = fresh();
  line = here(); const y = w.wire(r.out.send.low.rang, low.in.ring).show(r);
  one(errors(check(y)), "B003", line, /low\.ring/);
  w = fresh();
  line = here(); const z = w.wireEach(rk.out.peak).show(r);
  one(errors(check(z)), "B004", line, /an each family/, /\.wire\(<from>, <to>\)/);
  w = fresh();
  line = here(); const u = w.leave(r.out.send).show(r);
  one(errors(check(u)), "B004", line);
  w = fresh();
  line = here(); const v = w.leave(low.in.ring).show(r);
  one(errors(check(v)), "B004", line);
});

test("a member that names a Program that is not a part is B003, in .wire, .wireEach and .leave", () => {
  const low = bell()("low"), feet = board()("feet").pedal("up", { travel: 1 });
  const r = sender()("r").instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
  const calls = [(w) => w.wire(r.out.send.feet.stomp.up, low.in.ring), (w) => w.wireEach(r.out.send), (w) => w.leave(r.out.send.feet.stomp.up)];
  for (const call of calls) one(errors(check(call(workbench("t").part(r).part(low)).show(r))), "B003", null, /'feet' is not a part/, /\.part\(feet\)/);
  const other = board()("feet").pedal("up", { travel: 1 });
  one(errors(check(workbench("t").part(r).part(low).part(other).wireEach(r.out.send).show(r))), "B003", null, /another Program than the one 'r' holds/);
});

/** A router with two instruments of two languages, as a file's code makes them. */
function parts() {
  const lead = tone()("lead").voice("a", { ratio: 1 });
  const kit = drum()("kit").pad("kick", { tune: 0 });
  const mix = router()("mix").instrument(lead).instrument(kit).route("r", lead.in.note, { pitch: 60 });
  return { lead, kit, mix };
}

test("a file's part handed to nothing is refused; handed to .part, the same file builds its workbench", () => {
  const file = (handed) => () => {
    const { lead, kit, mix } = parts();
    const spare = tone()("spare").voice("a", { ratio: 2 });
    const w = workbench("studio").part(mix).part(lead).part(kit);
    return (handed ? w.part(spare) : w).show(mix);
  };
  const refusedRun = run(file(false));
  assert.deepEqual(codes(refusedRun.diagnostics), ["B020"]);
  assert.equal(refusedRun.record, null);
  const built = run(file(true));
  assert.deepEqual(errors(built.diagnostics), []);
  assert.equal(isWorkbench(built.record), true);
  assert.deepEqual(composedOf(built.record).composed.parts.map((p) => p.name), ["mix", "lead", "kit", "spare"]);
  assert.equal(composedOf(built.record).composed.parts[0].record, built.programs.mix.record, "the record run gives");
});

test("a file's read of $ is B003, a held param's read B021, and a file that returns something else B017", () => {
  const read = run(($) => { const { lead } = parts(); return workbench("t").part(lead).clock($.name).show(lead); });
  assert.deepEqual(codes(read.diagnostics).slice(0, 1), ["B003"]);
  assert.match(read.diagnostics[0].message, /the workbench language has no params/);
  seen.push(...read.diagnostics);
  const other = run(() => ({ program: workbench("t").part(A("a")).show("a") }));
  assert.deepEqual(codes(other.diagnostics), ["B017"]);
});

test("a held Program's override reaches the composed record, which a host rebuilds from", () => {
  const file = () => { const a = tone()("a").voice("v", { ratio: 1 }); return workbench("t").part(a).edge(a.frame.hz, a.frame.hz, { scale: 1 }).show(a); };
  assert.deepEqual(codes(errors(run(file).diagnostics)), ["S257"]);
  const plain = () => { const a = tone()("a").voice("v", { ratio: 1 }); return workbench("t").part(a).show(a); };
  const built = run(plain, { args: { "a.voice#0:1.ratio": 3 } });
  assert.equal(composedOf(built.record).composed.parts[0].record.voice.v.ratio, 3);
});

test("while a part is broken no check of the workbench runs: its wires are judged once the parts build", () => {
  const broken = B("b").param("gain", { value: Number.NaN }), a = A("a"), spare = B("c");
  const ds = check(workbench("t").part(a).part(broken).part(spare).wire(a.out.o, broken.in.i).wire(a.out.o, spare.in.i).wire(a.out.o, spare.in.i).show(a));
  assert.deepEqual(codes(ds), ["B004"], "no S112 of the sound parts' wires either: no check of the workbench runs");
});

after(spokenInItsOwnWords);

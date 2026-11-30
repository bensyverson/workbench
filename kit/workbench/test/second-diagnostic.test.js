// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// One mistake is one diagnostic: what the workbench's check once added after a refusal the kit had already made, and a
// fix that would only have led to the next refusal. The fixtures are not games: a gauge band over a chart, and a rack.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, defineUI } from "../../define/index.js";
import { sender, bell } from "../../define/fixtures/families.js";
import { page, composedOf } from "../index.js";
import { check, codes, errors, here, tiny, port, out, workbench } from "./helpers.js";

const A = tiny("prod", { out: { o: out("f64") } });

/** A producer, and two Programs of one name and one language, `b` the part and `b2` its twin. */
function twins() {
  const P = tiny("prod", { out: { o: out("f64") } });
  const B = tiny("cons", { in: { i: port("f64") }, out: { o: out("f64") } });
  defineUI(B, { views: { v: { element: "cons-v", module: "./v.js", frame: "px" } } });
  const a = P("a"), b = B("b"), b2 = B("b");
  return { a, b, b2, w: workbench("t").part(a).part(b) };
}

test("a wire into a same-named twin's handle is its B003 alone, not also S112 against the namesake", () => {
  const { a, b, b2, w } = twins();
  const x = w.wire(a.out.o, b.in.i).wire(a.out.o, b2.in.i).show(a);
  assert.deepEqual(codes(errors(check(x))), ["B003"]);
});

test("a twin's view is its B003 alone, not also S405 against the namesake's", () => {
  const { a, b, b2, w } = twins();
  const x = w.wire(a.out.o, b.in.i).show({ stack: [b.view.v, b2.view.v] });
  assert.deepEqual(codes(errors(check(x))), ["B003"]);
});

test("a twin's handle as a wire's producer, or in an .edge, is judged by no check of the namesake", () => {
  const one = twins();
  // b.out.o into b is S114, and the twin's out into b is not
  assert.deepEqual(codes(errors(check(one.w.wire(one.b2.out.o, one.b.in.i).show(one.a)))), ["B003"]);
  const two = twins();
  // two frames of one part are S257
  assert.deepEqual(codes(errors(check(two.w.wire(two.a.out.o, two.b.in.i).edge(two.b.frame.px, two.b2.frame.px, { scale: 1 }).show(two.a)))), ["B003"]);
});

test("the namesake's own handle is still judged after its twin's was refused", () => {
  const { a, b, b2, w } = twins();
  const x = w.wire(a.out.o, b2.in.i).wire(a.out.o, b.in.i).wire(a.out.o, b.in.i).show(a);
  assert.deepEqual(codes(errors(check(x))).sort(), ["B003", "S112"]);
});

// S113 cannot follow: a `to` member is an Event output, and an Event input is never required (D028). A Control can.
test("a .wireEach with refused options is that refusal alone: its input is not also said to have no wire (S120)", () => {
  const Bell = bell({ ports: { in: { hold: { seam: "Event<{ value: bool }>", note: "held down" } }, out: {} } });
  defineUI(Bell, { controls: { hold: { kind: "toggle", value: false } } });
  const low = Bell("low"), r = sender()("r").instrument(low).route("one", low.in.hold);
  const x = workbench("t").part(r).part(low).wireEach(r.out.send, { delay: 1 }).show("diagnostics");
  assert.deepEqual(codes(check(x)), ["B004"]);
});

test("after a B003 for a misspelled input, S120 does not offer the wire the author just tried to write", () => {
  const B = bell({ ports: { in: { hold: { seam: "Event<{ value: bool }>", note: "held down" }, mute: { seam: "Event<{ value: bool }>", note: "muted" } }, out: { held: { seam: "Event<{ value: bool }>", note: "what was held" } } } });
  defineUI(B, { controls: { hold: { kind: "toggle", value: false }, mute: { kind: "toggle", value: false } } });
  const said = (call) => {
    const low = B("low"), other = B("other");
    return check(call(workbench("t").part(low).part(other).wire(page.out.hold, other.in.hold).wire(page.out.mute, other.in.mute), low, other).show("diagnostics")).map((d) => `${d.code}${d.code === "S120" ? ` ${/Control '(\w+)'/.exec(d.message)[1]}` : ""}`).sort();
  };
  // the page's own Control into a misspelled input: that Control's S120 waits, and another's does not
  assert.deepEqual(said((w, low) => w.wire(page.out.hold, low.in.hodl)), ["B003", "S120 mute"]);
  // from another part: which input was meant is not known, and "wire that input from another part" is what was tried
  assert.deepEqual(said((w, low, other) => w.wire(other.out.held, low.in.hodl)), ["B003"]);
  assert.deepEqual(said((w) => w), ["S120 hold", "S120 mute"]);
});

test("S251 offers \"stretch\" for a quantity only where the two extents have one aspect", () => {
  const box = (w, h) => ({ dims: 2, note: "n", extent: () => ({ min: [0, 0], max: [w, h] }) });
  const tip = (seam, from, to) => {
    const a = tiny("gauge", { out: { o: out(`${seam}@band`) } }, { band: box(...from) })("a");
    const b = tiny("chart", { in: { i: port(`${seam}@plot`) } }, { plot: box(...to) })("b");
    const [d, ...rest] = check(workbench("t").part(a).part(b).wire(a.out.o, b.in.i).show(a));
    assert.deepEqual([d.code, rest.length], ["S251", 0]);
    return d.tip;
  };
  const unlike = tip("f64", [10, 1], [10, 10]);
  assert.doesNotMatch(unlike, /stretch/);
  assert.match(unlike, /\.edge\(a\.frame\.band, b\.frame\.plot, "fit"\)/);
  assert.match(unlike, /\{ scale: …, offset: … \}/);
  assert.match(tip("f64", [100, 50], [200, 100]), /"stretch"/, "one aspect: a quantity crosses a stretch");
  assert.match(tip("point2", [10, 1], [10, 10]), /"stretch"/, "a point crosses any stretch");
});

test("a workbench file stopped by a $ read is not also said to open a second Program", () => {
  const Bell = bell();
  let at = 0;
  const built = run(($) => {
    const a = Bell("a");
    const b = Bell("b");
    at = here(); const missing = $.nothing;
    return workbench("t").part(a).part(b).show(a);
  });
  assert.deepEqual(codes(built.diagnostics), ["B003"]);
  assert.equal(built.diagnostics[0].loc.start.line, at);
});

test("a workbench file's own error before workbench() opens escapes as itself, not as a second Program", () => {
  const Bell = bell();
  assert.throws(() => run(() => { const a = Bell("a"); const b = Bell("b"); misspelled(); return workbench("t").part(a).part(b).show(a); }), /misspelled is not defined/);
});

test("a wire written before its parts is still a wire after a .check() made before they were handed over", () => {
  const a = A("a"), b = tiny("cons", { in: { i: port("f64") } })("b");
  const w = workbench("t").wire(a.out.o, b.in.i);
  assert.ok(codes(w.check()).includes("B003"), "neither is held yet");
  const whole = w.part(a).part(b).show(a);
  assert.deepEqual(codes(check(whole)), []);
  assert.equal(composedOf(whole.build()).composed.wires.length, 1);
});

test("an .edge written with a twin's handle is that refusal alone: no wire across it is also said to have no path", () => {
  const P = tiny("prod", { out: { o: out("point2@px") } }), C = tiny("cons", { in: { i: port("point2@px") } });
  const a = P("a"), b = C("b"), b2 = C("b");
  const x = workbench("t").part(a).part(b).edge(a.frame.px, b2.frame.px, { scale: 1 }).wire(a.out.o, b.in.i).show(a);
  assert.deepEqual(codes(check(x)), ["B003"]);
});

test("a .wireEach or a .leave written with a twin's handle is that refusal alone", () => {
  const rig = () => {
    const low = bell()("low"), S = sender();
    const r = S("r").instrument(low).route("one", low.in.ring), r2 = S("r").instrument(low).route("one", low.in.ring);
    return { low, r, r2, w: workbench("t").part(r).part(low) };
  };
  const calls = [
    (g) => g.w.wireEach(g.r2.out.send),
    (g) => g.w.wireEach(g.r.out.send).wireEach(g.r2.out.send),
    (g) => g.w.wireEach(g.r2.out.send).wireEach(g.r.out.send),
    (g) => g.w.leave(g.r2.out.send.low.ring),
    (g) => g.w.wire(g.r.out.send.low.ring, g.low.in.ring).leave(g.r2.out.send.low.ring),
  ];
  for (const call of calls) assert.deepEqual(codes(check(call(rig()).show("diagnostics"))), ["B003"], String(call));
});

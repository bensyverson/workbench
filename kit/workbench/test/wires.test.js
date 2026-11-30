// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// What a wire plans and what it says when it is refused: the record and the plan of a wire, renames, drops and fills
// (S205, S206), the point of one axis, rates, loops (S115) and the queue bound (S116). Which call each code is placed
// at is s-codes.test.js's.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineRuntime, data, lambda, oneOf, list, struct } from "../../define/index.js";
import { register } from "../../define/registry.js";
import { maze, particles, particlesDecl, particlesGrammar } from "../../define/fixtures/seams-dialects.js";
import { tiny as runTiny } from "../../run/test/helpers.js";
import { composedOf, formatDiagnostic, queueProblems } from "../index.js";
import { check, codes, errors, tiny, out, port, event, pair, twoSides, spokenInItsOwnWords, workbench } from "./helpers.js";

const built = (w) => composedOf(w.build());
const printed = (w) => check(w).map((d) => formatDiagnostic(d));
const GRID = ["##########", "#..c...c.#", "#.##.###.#", "#c.....c.#", "#.###.##.#", "#...c....#", "#.#.###c.#", "##########"];
const steer = "(pl, pad) => { pl.dx = pad.left ? -1 : 0; }";
const level = (g = maze()) => g("level").grid(GRID).control(steer);
const fx = (g = particles()) => g("fx").bounds({ width: 320, height: 320 }).emitter("pop", { x: 160, y: 160, trigger: "burst" }).rate("(t, live) => 0").spawn("(p, rng) => { if (ev == null) return; p.pos = ev.at; p.life = inp.radius; }");

// ---- the composed record of a wire ----

test("coin-bursts builds clean: parts with their versions, the part shown, and the burst's position planned ×32 +[16, 48] by a fit edge", () => {
  const M = maze(), P = particles();
  register(M.lower, { version: "0.2.0" });
  register(P.lower, { version: "0.3.0" });
  const l = level(M), f = fx(P);
  const w = workbench("coin-bursts").part(l).part(f).edge(l.frame.cell, f.frame.px, "fit").wire(l.out.picked, f.in.burst).show(f);
  assert.deepEqual(check(w), []);
  const { composed: r, plan } = built(w);
  assert.equal(r.name, "coin-bursts");
  assert.deepEqual(r.parts.map((p) => [p.name, p.dialect, p.version]), [["level", "maze", "0.2.0"], ["fx", "particles", "0.3.0"]]);
  assert.equal(r.show, "fx");
  assert.deepEqual(r.wires, [{
    from: "level.out.picked", to: "fx.in.burst",
    convert: [{ field: "at", kind: "point", from: "maze.cell", to: "particles.px", fromId: "level.cell", toId: "fx.px", scale: [32, 32], offset: [16, 48] }],
    rename: {}, delay: false, dropped: [], delivery: "reliable",
  }]);
  // a "fit" step names the two boxes it was computed from
  assert.equal(plan.length, 1);
  assert.match(plan[0], /^level\.out\.picked → fx\.in\.burst: at: maze\.cell → particles\.px, point, ×32 \+\[16, 48\] \(fit at line \d+: \[-0\.5, -0\.5\]\.\.\[9\.5, 7\.5\] in \[0, 0\]\.\.\[320, 320\]\)$/);
});

test("an edge written out plans as written", () => {
  const l = level(), f = fx();
  const w = workbench("x").part(l).part(f).edge(l.frame.cell, f.frame.px, { scale: 32, offset: [16, 48] }).wire(l.out.picked, f.in.burst).show(f);
  assert.deepEqual(check(w), []);
  assert.deepEqual(built(w).composed.wires[0].convert[0].offset, [16, 48]);
});

test("a rate converts by its frame's edge alone; the kit's s joins every part with no .edge", () => {
  const w = pair(event("{ v: vec2@px/s, d: f64@s }"), event("{ v: vec2@px/s, d: f64@s }"), { rel: { scale: 4, offset: 1 } });
  assert.deepEqual(check(w), []);
  const conv = built(w).composed.wires[0].convert;
  assert.deepEqual(conv.find((x) => x.field === "v"), { field: "v", kind: "vector", rate: true, from: "prod.px", to: "cons.px", fromId: "a.px", toId: "b.px", scale: [4, 4], offset: [0, 0] });
  assert.deepEqual(conv.find((x) => x.field === "d"), { field: "d", kind: "quantity", from: "s", to: "s", fromId: "s", toId: "s", scale: [1], offset: [0] });
});

const celsius = () => tiny("ta", { out: { temp: { seam: "point1@c", from: "t", note: "air temperature, degrees Celsius" } } }, { c: { dims: 1, note: "degrees Celsius" } });
const degreesF = { f: { dims: 1, note: "degrees Fahrenheit" } };

test("point1: a 1-D position converts by scale and offset (100 C is 212 F)", () => {
  const a = celsius()("a"), b = tiny("tb", { in: { temp: { seam: "point1@f", note: "n", required: true } } }, degreesF)("b");
  const w = workbench("t").part(a).part(b).edge(a.frame.c, b.frame.f, { scale: 1.8, offset: 32 }).wire(a.out.temp, b.in.temp).show(a);
  assert.deepEqual(check(w), []);
  const { composed, plan } = built(w);
  assert.deepEqual(composed.wires[0].convert, [{ field: "", kind: "point", from: "ta.c", to: "tb.f", fromId: "a.c", toId: "b.f", scale: [1.8], offset: [32] }]);
  assert.match(plan[0], /point, ×1\.8 \+32/);
});

test("point1 is not a quantity; point1@s is an instant needing no .edge", () => {
  const a = celsius()("a"), q = tiny("tq", { in: { temp: { seam: "f64@f", note: "n", required: true } } }, degreesF)("q");
  const refused = workbench("t").part(a).part(q).edge(a.frame.c, q.frame.f, { scale: 1.8, offset: 32 }).wire(a.out.temp, q.in.temp).show(a);
  assert.deepEqual(codes(check(refused)), ["S201"], "a position does not feed a quantity");
  const t = tiny("t1", { out: { now: { seam: "point1@s", from: "t", note: "the instant" } } })("a");
  const u = tiny("t2", { in: { at: { seam: "point1@s", note: "n", required: true } } })("b");
  const w = workbench("t").part(t).part(u).wire(t.out.now, u.in.at).show(t);
  assert.deepEqual(check(w), []);
  assert.deepEqual(built(w).composed.wires[0].convert, [{ field: "", kind: "point", from: "s", to: "s", fromId: "s", toId: "s", scale: [1], offset: [0] }]);
});

// ---- renames, drops and fills ----

test("S205: a rename with an unknown field on either side, with a did-you-mean; a valid rename feeds pos into at", () => {
  const o = event("{ pos: point2@px }"), i = event("{ at: point2@px }");
  assert.deepEqual(codes(check(pair(o, i, { rel: { scale: 2 } }))), ["S202"], "unrenamed, the names do not meet");
  const good = pair(o, i, { rel: { scale: 2 }, opts: { rename: { pos: "at" } } });
  assert.deepEqual(check(good), []);
  const w = built(good).composed.wires[0];
  assert.deepEqual(w.rename, { pos: "at" });
  assert.deepEqual(w.convert.map((c) => c.field), ["at"]);
  const src = check(pair(o, i, { rel: { scale: 2 }, opts: { rename: { poss: "at" } } }));
  assert.deepEqual(codes(src), ["S205"], "a refused rename is one mistake: the wire is not compared further");
  assert.match(src[0].message, /no field 'poss'.*did you mean 'pos'/i);
  twoSides(src[0]);
  const dst = check(pair(o, i, { rel: { scale: 2 }, opts: { rename: { pos: "att" } } }));
  assert.deepEqual(codes(dst), ["S205"]);
  assert.match(dst[0].message, /no field 'att'.*did you mean 'at'/i);
});

test("S205: a wire may rename the fields of a list of records, as an Event may; a wire with no record takes no rename", () => {
  const state = { t: "f64", at: "v2", here: struct({ at: "v2" }), items: list(struct({ pos: "v2" }), 4) };
  const a = tiny("la", { out: { l: { seam: "list<{ pos: point2@px }, 4>", from: "items", note: "n" } } }, undefined, undefined, { state })("a");
  const b = tiny("lb", { in: { l: { seam: "list<{ at: point2@px }, 4>", note: "n", required: true } } })("b");
  const w = workbench("t").part(a).part(b).edge(a.frame.px, b.frame.px, { scale: 1 }).wire(a.out.l, b.in.l, { rename: { pos: "at" } }).show(a);
  assert.deepEqual(check(w), []);
  assert.deepEqual(built(w).composed.wires[0].rename, { pos: "at" });
  assert.deepEqual(built(w).composed.wires[0].convert.map((x) => x.field), ["[].at"], "the conversion names the consumer's field");
  assert.deepEqual(codes(check(pair(out("f64"), port("f64"), { opts: { rename: { a: "b" } } }))), ["S205"]);
});

test("a producer's extra record fields are dropped and listed", () => {
  const w = pair(event("{ n: f64, extra: str }"), event("{ n: f64 }"));
  assert.deepEqual(check(w), []);
  assert.deepEqual(built(w).composed.wires[0].dropped, ["extra"]);
  assert.match(built(w).plan[0], /; drops extra$/);
});

test("S206: a wire that drops a producer field and fills a compatible consumer field warns, naming the rename; it builds", () => {
  const o = event("{ n: f64, velocity: f64 }"), i = event("{ n: f64, vel: f64 = 0 }");
  const ds = check(pair(o, i));
  assert.deepEqual(codes(ds), ["S206"]);
  assert.equal(ds[0].severity, "warning");
  assert.match(ds[0].message, /velocity/);
  assert.match(ds[0].message, /vel/);
  assert.match(ds[0].tip, /rename: \{ velocity: "vel" \}/);
  twoSides(ds[0]);
  assert.deepEqual(built(pair(o, i)).composed.wires[0].fill, { vel: 0 }, "the default may be intended: the build does not throw");
  // an explicit rename wins and fills nothing, so it does not warn
  assert.deepEqual(check(pair(o, i, { opts: { rename: { velocity: "vel" } } })), []);
  // a dropped field of another kind than the filled one is no likely rename; nor is a fill with nothing dropped
  assert.deepEqual(codes(check(pair(event("{ n: f64, velocity: str }"), i))), []);
  assert.deepEqual(codes(check(pair(event("{ n: f64 }"), i))), []);
  // a real error still throws, with the warning listed beside it
  assert.deepEqual(codes(check(pair(event("{ velocity: f64 }"), event("{ n: f64, vel: f64 = 0 }")))), ["S202", "S206"]);
});

test("S206 says what a wire that builds will do, and offers set beside the rename, never a rename alone as the fix", () => {
  // a running total the consumer does not take, and a per-event field it fills with its default
  const ds = check(pair(event("{ n: f64, collected: f64 }"), event("{ n: f64, points: f64 = 0 }")));
  assert.deepEqual(codes(ds), ["S206"]);
  assert.doesNotMatch(ds[0].message, /cannot feed/, "the wire builds and works: it is a warning");
  assert.match(ds[0].message, /^a\.out\.o → b\.in\.i: the wire drops collected, which b\.in\.i does not take, and gives points its default \(points: f64 = 0\)/);
  assert.match(ds[0].tip, /set: \{ points: <value> \}/, "a constant is as likely as a rename");
  assert.match(ds[0].tip, /rename: \{ collected: "points" \}/);
  assert.match(ds[0].tip, /only if collected means what points does/);
  assert.doesNotMatch(ds[0].tip, /^if collected was meant to feed points, rename it/);
});

test("S206's fix says how to state an intended default: set it to the default, which silences the warning", () => {
  const o = event("{ n: f64, collected: f64 }"), i = event("{ n: f64, points: f64 = 1 }");
  const [d] = check(pair(o, i));
  assert.match(d.tip, /if the default is intended, say so: .*set: \{ points: 1 \}/);
  assert.doesNotMatch(d.tip, /ignore this/);
  assert.deepEqual(check(pair(o, i, { opts: { set: { points: 1 } } })), [], "the stated default no longer warns");
});

test("S206 still warns when the two fields' frames are joined, and the suggested rename plans cleanly", () => {
  const o = event("{ n: f64, radius: f64@px }"), i = event("{ n: f64, size: f64@px = 1 }");
  const ds = check(pair(o, i, { rel: { scale: 1 } }));
  assert.deepEqual(codes(ds), ["S206"]);
  assert.match(ds[0].tip, /rename: \{ radius: "size" \}/);
  assert.deepEqual(check(pair(o, i, { rel: { scale: 1 }, opts: { rename: { radius: "size" } } })), []);
});

test("S206 stays silent when the rename it would suggest is S251: no frame path joins the two fields' frames", () => {
  const o = event("{ n: f64, radius: f64@px }"), i = event("{ n: f64, duration: f64@s = 2 }");
  assert.deepEqual(codes(check(pair(o, i))), [], "different dims: the rename would be S251, so no warning");
  assert.deepEqual(codes(check(pair(o, i, { opts: { rename: { radius: "duration" } } }))), ["S251"], "the rename really is refused");
  // same dims but no edge between the frames: also no warning
  const j = event("{ n: f64, size: f64@px = 1 }");
  assert.deepEqual(codes(check(pair(o, j, { fb: { px: { dims: 2, note: "p" }, other: { dims: 2, note: "o" } } }))), []);
});

// ---- frames named in what is said ----

test("S251 between the kit's s and a package's own 1-dim frame says s relates to no package frame, and offers no .edge on s", () => {
  const a = tiny("sa", { out: { d: { seam: "f64@s", from: "t", note: "n" } } })("a");
  const b = tiny("sm", { in: { d: { seam: "f64@ms", note: "n", required: true } } }, { ms: { dims: 1, note: "milliseconds" } })("b");
  const ds = check(workbench("t").part(a).part(b).wire(a.out.d, b.in.d).show(a));
  assert.deepEqual(codes(ds), ["S251"]);
  assert.ok(!/\.edge\(a\.frame\.s/.test(ds[0].tip), ds[0].tip);
  assert.match(ds[0].tip, /s relates to no package frame/);
  assert.match(formatDiagnostic(ds[0]), /fix: .*relates to no package frame/);
});

test("S253 across two parts names each path's edges, a Dialect's own among them", () => {
  const a = tiny("prod", { out: { o: event("{ at: point2@px }") } }, { px: { dims: 2, note: "p" }, cell: { dims: 2, note: "c" } }, () => [{ from: "cell", to: "px", scale: 2 }])("a");
  const b = tiny("cons", { in: { i: event("{ at: point2@px }") } })("b");
  const ds = check(workbench("t").part(a).part(b).edge(a.frame.px, b.frame.px, { scale: 1 }).edge(a.frame.cell, b.frame.px, { scale: 3 }).show(a));
  assert.deepEqual(codes(ds), ["S253"]);
  assert.match(ds[0].message, /prod\.cell → prod\.px \(prod's edges\)/);
  twoSides(ds[0]);
});

test("S251 offers fit beside an ordinary edge, and no anchor: an anchor is a stacked view's fix", () => {
  const ds = printed(pair(event("{ at: point2@px }"), event("{ at: point2@px }")));
  assert.equal(ds.length, 1);
  assert.match(ds[0], / S251 a\.out\.o cannot feed b\.in\.i/);
  assert.match(ds[0], /fix: write \.edge\(a\.frame\.px, b\.frame\.px, "fit"\)/);
  assert.doesNotMatch(ds[0], /anchor/);
});

test("formatDiagnostic prints no side lines when both sides name the same part (one Dialect's own edges disagreeing)", () => {
  const side = { part: "screen", dialect: "arcade", version: "0.1.0" };
  const d = { code: "S253", severity: "error", message: "part 'screen': the arcade Dialect's edges relate arcade.cell to arcade.px twice, and the two disagree", tip: "draw with image only", file: "workbench.js", loc: { start: { line: 165 } }, from: side, to: { ...side } };
  const text = formatDiagnostic(d);
  assert.ok(text.includes("S253"), text);
  assert.ok(!/\n {2}from:/.test(text), text);
  assert.ok(!/\n {2}to: {3}/.test(text), text);
  assert.match(text, /\n {2}fix: draw with image only/);
});

test("S102's tip teaches a workbench's name with a placeholder", () => {
  const a = tiny("prod", {})("a");
  const [named] = check(workbench("Bad Name").part(a).show(a));
  assert.equal(named.tip, 'workbench("<name>")');
});

// ---- loops ----

const node = (n) => tiny(n, { out: { o: event("{ n: f64 }") }, in: { i: event("{ n: f64 }") } });

test("S115: a loop names itself the same in every order of the calls; a delay on either wire breaks it, and the record carries it", () => {
  const A = node("one"), B = node("two");
  const loop = (da, db, swap = false) => {
    const a = A("a"), b = B("b");
    const w = workbench("t").part(a).part(b);
    return (swap ? w.wire(b.out.o, a.in.i, db).wire(a.out.o, b.in.i, da) : w.wire(a.out.o, b.in.i, da).wire(b.out.o, a.in.i, db)).show(a);
  };
  const ds = check(loop());
  assert.deepEqual(codes(ds), ["S115"]);
  assert.match(ds[0].message, /a → b → a/);
  assert.match(ds[0].tip, /a → b: \.wire\(a\.out\.o, b\.in\.i, \{ delay: true \}\); or b → a: \.wire\(b\.out\.o, a\.in\.i, \{ delay: true \}\)/, "every hop is offered");
  assert.deepEqual(check(loop(undefined, undefined, true)).map((d) => [d.code, d.message]), ds.map((d) => [d.code, d.message]), "the same verdict, word for word");
  assert.deepEqual(check(loop({ delay: true })), []);
  assert.deepEqual(check(loop(undefined, { delay: true })), []);
  assert.deepEqual(check(loop({ delay: true }, undefined, true)), []);
  assert.deepEqual(built(loop({ delay: true })).composed.wires.map((w) => w.delay), [true, false]);
});

test("S115: with two parallel wires closing the loop, the message and fix do not depend on .wire order, and name every wire of a hop", () => {
  const P = tiny("pp", { out: { x: out("point2@px"), y: out("point2@px") }, in: { x: { seam: "point2@px", note: "n", default: [0, 0] }, y: { seam: "point2@px", note: "n", default: [0, 0] } } });
  const cycle = (order, delays = {}) => {
    const a = P("a"), b = P("b");
    const ws = { ax: [a.out.x, b.in.x], ay: [a.out.y, b.in.y], bx: [b.out.x, a.in.x] };
    let w = workbench("t").part(a).part(b).edge(a.frame.px, b.frame.px, { scale: 1 });
    for (const k of order) w = w.wire(ws[k][0], ws[k][1], delays[k] ? { delay: true } : undefined);
    return check(w.show(a));
  };
  const first = cycle(["ax", "ay", "bx"]), second = cycle(["ay", "ax", "bx"]), third = cycle(["bx", "ay", "ax"]);
  assert.deepEqual(codes(first), ["S115"]);
  for (const other of [second, third]) {
    assert.equal(other[0].message, first[0].message);
    assert.equal(other[0].tip, first[0].tip);
  }
  for (const w of ["a.out.x", "a.out.y", "b.out.x"]) assert.ok(first[0].message.includes(w), `${w} in ${first[0].message}`);
  // the fix: delay every wire between two neighbors of the loop
  assert.match(first[0].tip, /a\.out\.x, b\.in\.x.*a\.out\.y, b\.in\.y/);
  assert.deepEqual(cycle(["ax", "ay", "bx"], { ax: true, ay: true }), [], "delaying both parallel wires breaks the loop");
  assert.deepEqual(codes(cycle(["ax", "ay", "bx"], { ax: true })), ["S115"], "delaying one of them does not");
  assert.deepEqual(cycle(["ax", "ay", "bx"], { bx: true }), []);
});

// ---- what a broken or unknown end leaves unsaid ----

test("S113 is not reported for an input some wire names, though the output it reads is unknown", () => {
  const A = tiny("pa", { out: { p: out("point2@px") } }), C = tiny("pc", { in: { p: { seam: "point2@px", note: "n", required: true } } });
  const a = A("a"), c = C("c");
  assert.deepEqual(codes(check(workbench("t").part(a).part(c).wire(a.out.nope, c.in.p).show(a))), ["B003"]);
  const a2 = A("a"), c2 = C("c");
  assert.deepEqual(codes(check(workbench("t").part(a2).part(c2).show(a2))), ["S113"], "a genuinely unwired input is still reported");
});

test("S301 for a held part's handle read as a value in the file's code", () => {
  const l = level(), f = fx();
  assert.ok(Number.isNaN(l.out.player * 2));
  const ds = check(workbench("t").part(l).part(f).edge(l.frame.cell, f.frame.px, "fit").wire(l.out.picked, f.in.burst).show(f));
  assert.deepEqual(codes(ds), ["S301"]);
  assert.match(ds[0].message, /level\.out\.player is read as a value/);
});

test("a part's warnings reach the workbench's check, and the workbench still builds", () => {
  const G = runTiny("w", { state: { t: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { y: { kind: "decl", args: [data(oneOf("string", lambda("k")))] } } }, { clock: () => ({ tick: 1 / 4 }), init: () => ({ t: 0 }), step: (s) => s }).grammar;
  const box = G("box").size(1).y("() => 1 +"); // arrow-looking text, kept as text: B007, a warning
  const w = workbench("c").part(box).show(box);
  const ds = check(w);
  assert.deepEqual(ds.map((d) => [d.code, d.severity]), [["B007", "warning"]]);
  assert.equal(built(w).composed.parts[0].name, "box");
  const clean = G("box").size(1).y("plain text");
  assert.deepEqual(check(workbench("c").part(clean).show(clean)), []);
  const bad = G("box").size("big");
  assert.ok(errors(check(workbench("c").part(bad).show(bad))).some((d) => d.code.startsWith("B")), "a part's error is still an error");
});

// ---- the queue bound ----

/** level → fx with the maxes and clocks given; `fxDecl` lets a case change the input's delivery. */
function bursts({ levelTick = 1 / 8, fxClock = { tick: 1 / 30 }, max = 8, inMax = 8, runtimes = true, delivery } = {}) {
  const M = maze();
  const decl = particlesDecl();
  if (delivery) decl.ports.in.burst.delivery = delivery;
  const P = particlesGrammar(defineDialect(decl));
  if (runtimes) {
    const rt = (g, clock, events) => defineRuntime(g, { clock: () => clock, init: () => ({}), step: (s) => s, events });
    rt(M, { tick: levelTick }, { out: { picked: max } });
    rt(P, fxClock, { in: { burst: inMax } });
  }
  const l = level(M), f = fx(P);
  return workbench("t").part(l).part(f).edge(l.frame.cell, f.frame.px, "fit").wire(l.out.picked, f.in.burst).show(f);
}

test("S116: a reliable wire whose queue can outgrow the consumer's max names both sides and offers both fixes", () => {
  // level ticks every 1/8 s, fx every 1/4 s: two level steps of up to 8 records each between two fx steps
  const w = bursts({ fxClock: { tick: 1 / 4 } });
  const ds = check(w);
  assert.deepEqual(codes(ds), ["S116"]);
  twoSides(ds[0]);
  assert.match(ds[0].message, /level\.out\.picked → fx\.in\.burst can hold 16 records/);
  assert.match(ds[0].message, /fx\.in\.burst takes at most 8/);
  assert.match(ds[0].tip, /burst: 16/);
  assert.match(ds[0].tip, /keepLast: 8/);
  assert.throws(() => w.build(), /S116/);
});

test("S116 is not reported where the bound fits: 1/8 into 1/30, a demand consumer, keepLast, no runtimes", () => {
  assert.deepEqual(codes(check(bursts())), []);
  // a demand consumer is woken by the Event, so it takes one producer step's records
  assert.deepEqual(codes(check(bursts({ fxClock: { demand: true } }))), []);
  // keepLast is lossy by the consumer's choice
  assert.deepEqual(codes(check(bursts({ fxClock: { tick: 1 / 4 }, delivery: { keepLast: 8 } }))), []);
  // without runtimes the clocks are unknown, and nothing is sized
  assert.deepEqual(codes(check(bursts({ fxClock: { tick: 1 / 4 }, runtimes: false }))), []);
});

test("S116: a frame consumer is bounded by the catch-up cap, which kit/run sets for its own sizing", () => {
  // level ticks every 1/60 s; a frame step may cover up to 1/15 s of workbench time: 4 level steps, 32 records
  const w = bursts({ levelTick: 1 / 60, fxClock: { frame: true } });
  const ds = check(w);
  assert.deepEqual(codes(ds), ["S116"]);
  assert.match(ds[0].message, /can hold 32 records/);
  // a short enough cap sizes the same wire to fit
  const composed = built(bursts({ levelTick: 1 / 60, fxClock: { frame: true }, runtimes: false })).composed;
  const M = maze(), P = particles();
  const runtimes = [
    defineRuntime(M, { clock: () => ({ tick: 1 / 60 }), init: () => ({}), step: (s) => s, events: { out: { picked: 8 } } }),
    defineRuntime(P, { clock: () => ({ frame: true }), init: () => ({}), step: (s) => s, events: { in: { burst: 8 } } }),
  ];
  const wires = composed.wires.map((x) => ({ from: { part: "level", name: "picked" }, to: { part: "fx", name: "burst" }, delivery: x.delivery }));
  assert.equal(queueProblems(composed.parts, wires, runtimes).length, 1);
  assert.deepEqual(queueProblems(composed.parts, wires, runtimes, { catchUp: 1 / 60 }), []);
});

after(spokenInItsOwnWords);

// A fresh verifier's probes of 48e0c57 (the fixes to held Programs, ctx.programs and several-Program files): the five
// findings of the first review reproduced by probes of its own (green), and what the verifier found (skipped, red,
// each to be filed). The languages are fixtures/holders.js's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, defineGrammar, name, data, program, handle, oneOf } from "../index.js";
import { tone, drum, router } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);
/** A tone Program. @param {string} [n] @returns {any} */
const lead = (n = "lead") => /** @type {any} */ (tone()(n)).voice("a", { ratio: 1 });

// The first review's five findings, each by a probe of the verifier's own

test("verify 1: a Program of the wrong Dialect at a program(ns, { dialect }) is B004, and B002 and a bad name show too", () => {
  const r = router(), d = drum();
  const wrong = run(() => /** @type {any} */ (r("mix")).lead(/** @type {any} */ (d("kit")).pad("kick", { tune: 1 })).instrument(lead("solo")));
  assert.deepEqual(codes(wrong.diagnostics), ["B004"]);
  const twin = run(() => /** @type {any} */ (r("mix")).instrument(lead("a")).instrument(/** @type {any} */ (d("a")).pad("kick", { tune: 1 })));
  assert.deepEqual(codes(twin.diagnostics), ["B002"]);
  assert.deepEqual(codes(run(() => /** @type {any} */ (r("mix")).instrument(lead("my lead"))).diagnostics), ["B004"]);
  assert.deepEqual(run(() => /** @type {any} */ (r("mix")).lead(lead()).instrument(lead("b"))).diagnostics, []);
});

test("verify 2: strays that hold each other are each B020; a chain into a ring names its head and the ring", () => {
  const r = router();
  const ring = run(() => { const a = /** @type {any} */ (r("a")), b = /** @type {any} */ (r("b")); a.instrument(b); b.instrument(a); return /** @type {any} */ (r("mix")).tempo(1); });
  assert.deepEqual(codes(ring.diagnostics), ["B020", "B020"]);
  const chain = run(() => { const a = /** @type {any} */ (r("a")), b = /** @type {any} */ (r("b")), c = /** @type {any} */ (r("c")); a.instrument(b); b.instrument(c); c.instrument(b); return /** @type {any} */ (r("mix")).tempo(1); });
  assert.deepEqual(codes(chain.diagnostics), ["B020", "B020", "B020"]);
  const diamond = run(() => { const l = lead(); return /** @type {any} */ (r("a")).instrument(/** @type {any} */ (r("b")).instrument(l)).instrument(/** @type {any} */ (r("c")).instrument(l)); });
  assert.deepEqual(diamond.diagnostics, [], "a Program reached two ways is handed over");
});

test("verify 3: a descriptor gives a view, not the shared data, and nothing one check writes reaches another holder's", () => {
  const t = tone();
  /** @type {unknown[]} */
  const seen = [];
  const a = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => {
    const port = Object.getOwnPropertyDescriptor(ctx.programs.lead.in, "gain")?.value;
    try { port.note = "changed"; } catch (e) { seen.push(/** @type {Error} */ (e).constructor.name); }
    try { Object.setPrototypeOf(ctx.programs.lead.in, { x: 1 }); } catch (e) { seen.push(/** @type {Error} */ (e).constructor.name); }
  } });
  const b = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { seen.push(ctx.programs.other.in.gain.note); } });
  run(() => /** @type {any} */ (a("m1")).instrument(/** @type {any} */ (t("lead")).voice("a", { ratio: 1 })));
  run(() => /** @type {any} */ (b("m2")).instrument(/** @type {any} */ (t("other")).voice("a", { ratio: 1 })));
  assert.deepEqual(seen, ["TypeError", "TypeError", "the output level"]);
  const missing = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { Object.getOwnPropertyDescriptor(ctx.programs.lead.in, "gain")?.value.nope; } });
  assert.deepEqual(codes(run(() => /** @type {any} */ (missing("m")).instrument(lead())).diagnostics), ["D037"]);
});

test("verify 4: of the names a runtime probes, only then and toJSON answer undefined", () => {
  for (const [n, want] of /** @type {const} */ ([["constructor", ["D037"]], ["toString", ["D037"]], ["valueOf", ["D037"]], ["inspect", ["D037"]], ["nodeType", ["D037"]], ["then", []], ["toJSON", []]])) {
    const r = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { ctx.programs.lead.in[n]; } });
    assert.deepEqual(codes(run(() => /** @type {any} */ (r("m")).instrument(lead())).diagnostics), want, n);
  }
});

test("verify 5: a slot's check reads a held Program as finally declared, with the args and record of its call", () => {
  /** @type {unknown[]} */
  const seen = [];
  const r = router({ tap: (/** @type {any} */ c, /** @type {any} */ ctx) => { seen.push(ctx.programs.lead.param.late.value, JSON.stringify(c.args), "tempo" in ctx.program); } });
  const built = run(() => { const l = lead(); const m = /** @type {any} */ (r("m")).instrument(l).tap(l.out.level); l.param("late", { value: 3 }); return m.tempo(2); });
  assert.deepEqual(built.diagnostics, []);
  assert.deepEqual(seen, [3, JSON.stringify([{ part: "lead", side: "out", name: "level" }]), false]);
});

// What the verifier found: each red, skipped until it is filed and fixed

test("guess build: a file that picks what it returns by $ is judged by the guessed value (B017), not the returned Program's", { skip: "issue AR9Y50, item 1" }, () => {
  const t = tone(), r = router();
  const built = run((/** @type {any} */ $) => {
    const mix = /** @type {any} */ (r("mix")).param("pick", { value: 1 });
    const l = /** @type {any} */ (t("lead")).param("pick", { value: 0 }).voice("a", { ratio: 1 });
    mix.instrument(l);
    return $.pick ? mix : null; // mix's own pick is 1: this returns mix
  });
  assert.deepEqual(built.diagnostics, [], `got ${codes(built.diagnostics)}: the guess answered lead's 0`);
});

test("guess build: a file whose code throws only on the guessed value reports that throw", { skip: "issue AR9Y50, item 1" }, () => {
  const t = tone(), r = router();
  const file = (/** @type {any} */ $) => {
    const mix = /** @type {any} */ (r("mix")).param("n", { value: 2 });
    const l = /** @type {any} */ (t("lead")).param("n", { value: 0 }).voice("a", { ratio: 1 });
    if ($.n === 0) throw new Error("n is 0"); // mix's own n is 2
    return mix.instrument(l).tempo($.n);
  };
  assert.equal(/** @type {any} */ (run(file)).record?.tempo, 2);
});

test("ctx.programs: structuredClone of a part's param or port throws a DataCloneError out of run", { skip: "issue AR9Y50, item 2" }, () => {
  /** @type {unknown} */
  let copy;
  const r = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { copy = structuredClone(ctx.programs.lead.param.cut); } });
  assert.doesNotThrow(() => run(() => /** @type {any} */ (r("m")).instrument(/** @type {any} */ (tone()("lead")).param("cut", { value: 2 }).voice("a", { ratio: 1 }))));
  assert.deepEqual(copy, { value: 2 });
});

test("ctx.programs: assert.deepEqual on a view is refused (D037 for constructor), twice for one read", { skip: "issue AR9Y50, item 2" }, () => {
  const r = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { assert.deepEqual(ctx.programs.lead.frame.hz, { dims: 1 }); } });
  assert.deepEqual(run(() => /** @type {any} */ (r("m")).instrument(lead())).diagnostics, []);
});

test("a deferred slot check's refusal now follows a later call's refusal; at 4b2546d it came first", { skip: "issue AR9Y50, item 3" }, () => {
  const r = router({ route: (/** @type {any} */ _c, /** @type {any} */ ctx) => { ctx.error("R003", "always"); } });
  const built = run(() => { const l = lead(); return /** @type {any} */ (r("mix")).instrument(l).route("a", l.in.note).tempo("x"); });
  assert.deepEqual(codes(built.diagnostics), ["R003", "B004"]);
});

test("a deferred slot check runs again at each analysis: .check() in the file, then run, runs it twice", { skip: "issue AR9Y50, item 3" }, () => {
  let n = 0;
  const r = router({ route: () => { n++; } });
  run(() => { const l = lead(); const m = /** @type {any} */ (r("mix")).instrument(l).route("a", l.in.note); m.check(); return m; });
  assert.equal(n, 1);
});

test("a slot check's own bug no longer escapes at its call, so Program code that catches it cannot", { skip: "issue AR9Y50, item 3" }, () => {
  const r = router({ route: () => { throw new TypeError("check bug"); } });
  assert.doesNotThrow(() => run(() => { const l = lead(); const m = /** @type {any} */ (r("mix")).instrument(l); try { m.route("r", l.in.note); } catch { m.tempo(9); } return m; }));
});

test("D038: a check that returns any object with a then method is refused as async", { skip: "issue AR9Y50, item 4" }, () => {
  const r = router({ route: () => ({ then() {} }) });
  assert.deepEqual(run(() => { const l = lead(); return /** @type {any} */ (r("mix")).instrument(l).route("a", l.in.note); }).diagnostics, []);
});

test("a file of two roots of a Grammar that takes no Program, with a host value typo, now throws instead of B016", { skip: "issue AR9Y50, item 6" }, () => {
  const t = tone();
  const built = run(() => { const a = /** @type {any} */ (t("a")).param("c", { value: 1 }).voice("v", { ratio: 1 }); t("b"); return a; }, { values: { cc: 1 } });
  assert.deepEqual(codes(built.diagnostics), ["B016"]);
});

test("D011 misses forms told apart only by an optional key: a fitting value of the second form is still B003", { skip: "issue AR9Y50, item 7" }, () => {
  const g = defineGrammar(router().dialect, { root: "r", constructs: { r: { opens: [name()], slots: {
    a: { kind: "decl", args: [program("pa")] }, b: { kind: "decl", args: [program("pb")] },
    take: { kind: "decl", args: [data(oneOf({ h: handle("in", { of: "pa" }), "n?": "number" }, { h: handle("in", { of: "pb" }), "n?": "string" }))] },
  } } } });
  const built = run(() => { const l = lead(); return /** @type {any} */ (g("m")).b(l).take({ h: l.in.gain }); });
  assert.deepEqual(built.diagnostics, [], `got ${codes(built.diagnostics)}: either D011 at defineGrammar, or the value builds`);
});

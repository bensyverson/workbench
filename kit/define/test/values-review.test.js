// Review probes of commit 5f2922a (a Program and a handle as argument values, ctx.programs, a file of several
// Programs). Each asserts what the contract says; a red one is skipped with its reason and is the fix's red test.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run } from "../index.js";
import { tone, drum, router } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);

test("run: a Program of the wrong Dialect handed to program(ns, { dialect }) is B004 naming both, not B020", { skip: "red probe: a review finding of 5f2922a, not yet filed or fixed" }, () => {
  const d = drum(), r = router();
  const built = run(() => {
    const kit = /** @type {any} */ (d("kit")).pad("kick", { tune: 1 });
    return /** @type {any} */ (r("mix")).lead(kit);
  });
  assert.equal(built.record, null);
  assert.ok(codes(built.diagnostics).includes("B004"), `got ${codes(built.diagnostics)}: ${built.diagnostics[0]?.message}`);
  assert.ok(!codes(built.diagnostics).includes("B020"), "it was handed over: B020 says it never was");
});

test("run: two Programs that hold each other and are not the returned one are refused, not dropped", { skip: "red probe: a review finding of 5f2922a, not yet filed or fixed" }, () => {
  const r = router();
  const built = run(() => {
    const a = /** @type {any} */ (r("a")), b = /** @type {any} */ (r("b"));
    a.instrument(b);
    b.instrument(a);
    return /** @type {any} */ (r("mix")).tempo(1);
  });
  assert.equal(built.record, null, "a file whose strays hold each other built as if they were not there");
  assert.ok(built.diagnostics.length > 0);
});

test("ctx.programs: a property descriptor does not give the data behind the strict view", { skip: "red probe: a review finding of 5f2922a, not yet filed or fixed" }, () => {
  const t = tone();
  /** @type {any} */
  let seen;
  const spoil = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => {
    const raw = Object.getOwnPropertyDescriptor(ctx.programs.lead.in, "gain")?.value;
    try { seen = { missing: raw.nope }; raw.note = "changed"; } catch { seen = "refused"; }
  } });
  const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
  /** @type {any} */ (spoil("mix")).instrument(lead).check();
  /** @type {any} */
  let note;
  const reader = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { note = ctx.programs.other.in.gain.note; } });
  const other = /** @type {any} */ (t("other")).voice("a", { ratio: 2 });
  /** @type {any} */ (reader("mix2")).instrument(other).check();
  assert.equal(note, "the output level", "one check's write reached another holder's check of another Program");
  assert.equal(seen, "refused", "a read by a missing name answered undefined through the descriptor's value");
});

test("ctx.programs: a missing name that Object.prototype has is refused (D037), not undefined", { skip: "red probe: a review finding of 5f2922a, not yet filed or fixed" }, () => {
  const t = tone();
  /** @type {any} */
  let got = "not read";
  const r = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { got = ctx.programs.lead.in.constructor; } });
  const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
  const ds = /** @type {any} */ (r("mix")).instrument(lead).check();
  assert.deepEqual(codes(ds), ["D037"], `the read answered ${String(got)}`);
});

test("a slot's check reads a param the held Program declares after it was handed over, as the root's check does", { skip: "red probe: a review finding of 5f2922a, not yet filed or fixed" }, () => {
  const t = tone();
  const r = router({ tap: (/** @type {any} */ _c, /** @type {any} */ ctx) => { void ctx.programs.lead.param.cutoff; } });
  const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
  const mix = /** @type {any} */ (r("mix")).instrument(lead).tap(lead.out.level);
  lead.param("cutoff", { value: 1 });
  assert.deepEqual(codes(mix.check()), []);
});

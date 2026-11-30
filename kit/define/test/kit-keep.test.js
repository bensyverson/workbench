// What the kit's own language needs of a check beyond ctx (the workbench Grammar's root check): a value kept beside
// the record that is built, a held Program's package version, and whether a held Program holds another of ctx's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run } from "../index.js";
import { defineKitGrammar } from "../grammar.js";
import { held, holdsSame, keepBeside, keptBeside } from "../held.js";
import { register } from "../registry.js";
import { router, tone } from "../fixtures/holders.js";

/** A router whose root check keeps the names it holds. */
const keeping = (/** @type {{ n: number }} */ count) => router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { count.n++; keepBeside(ctx, { n: count.n, names: Object.keys(ctx.programs) }); } }, defineKitGrammar);

test("what a check keeps is beside the record .build() returns, and the record run returns", () => {
  const count = { n: 0 };
  const mix = keeping(count);
  const record = /** @type {any} */ (mix("mix")).instrument(tone()("lead")).build();
  assert.deepEqual(keptBeside(record), { n: 1, names: ["lead"] });
  const built = run(() => /** @type {any} */ (mix("mix")).instrument(tone()("lead")));
  assert.deepEqual(keptBeside(/** @type {object} */ (built.record)), { n: 2, names: ["lead"] });
  assert.equal(keptBeside({}), undefined);
});

test("a held Program's record has what its own check kept, and its holder's has not", () => {
  const count = { n: 0 };
  const mix = keeping(count);
  const outer = router({}, defineKitGrammar);
  const built = run(() => /** @type {any} */ (outer("outer")).instrument(/** @type {any} */ (mix("inner")).instrument(tone()("lead"))));
  assert.deepEqual(keptBeside(built.programs.inner.record), { n: 1, names: ["lead"] });
  assert.equal(keptBeside(/** @type {object} */ (built.record)), undefined);
});

test("nothing is kept where the check keeps nothing the second time", () => {
  let first = true;
  const mix = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { if (first) keepBeside(ctx, 1); first = false; } }, defineKitGrammar);
  const b = /** @type {any} */ (mix("mix"));
  assert.equal(keptBeside(b.build()), 1);
  assert.equal(keptBeside(b.build()), undefined);
});

test("keepBeside and holdsSame take only a check's ctx", () => {
  assert.throws(() => keepBeside({}, 1), TypeError);
  assert.throws(() => holdsSame({}, "a", "b"), TypeError);
});

test("held(ctx) gives a held Program's package version when one was registered, and no key otherwise", () => {
  /** @type {any} */
  let seen;
  const mix = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { seen = held(ctx); } }, defineKitGrammar);
  const versioned = tone();
  register(versioned.lower, { version: "1.2.3" });
  assert.deepEqual(/** @type {any} */ (mix("mix")).instrument(versioned("a")).instrument(tone()("b")).check(), []);
  assert.equal(seen.a.version, "1.2.3");
  assert.equal("version" in seen.b, false);
});

test("holdsSame says whether the Program a held one holds by a name is one ctx holds", () => {
  /** @type {boolean[]} */
  const said = [];
  const t = tone();
  const outer = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { said.push(holdsSame(ctx, "inner", "lead"), holdsSame(ctx, "inner", "none"), holdsSame(ctx, "none", "lead")); } }, defineKitGrammar);
  const inner = router({}, defineKitGrammar);
  const lead = t("lead");
  assert.deepEqual(/** @type {any} */ (outer("o")).instrument(/** @type {any} */ (inner("inner")).instrument(lead)).instrument(lead).check(), []);
  assert.deepEqual(said, [true, false, false]);
  said.length = 0;
  assert.deepEqual(/** @type {any} */ (outer("o")).instrument(/** @type {any} */ (inner("inner")).instrument(lead)).instrument(t("lead")).check(), []);
  assert.deepEqual(said, [false, false, false], "another Program of the same name is not the same");
});

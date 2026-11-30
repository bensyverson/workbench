// What a Grammar of the kit's own has that a package's has not (project/2026-11-29-workbench-dialect-draft.md, rows 2,
// 6, 7 and 13 of "What stage 3 needs of stage 2"): the kit's letters and both sides on a diagnostic, and `held(ctx)`,
// which gives each held Program's record and what its builder's defineUI and defineRuntime registered. The holders are
// the routing and layout languages of fixtures/holders.js; none of this is exported by kit/define's index.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineUI, defineRuntime, exact, name, data, run, siteOf, DefinitionError } from "../index.js";
import { defineKitGrammar } from "../grammar.js";
import { held } from "../held.js";
import { tone, router, layout } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);
/** The line this is called on. */
const here = () => Number(/:(\d+):\d+\)?$/.exec(String(new Error().stack).split("\n")[2])?.[1]);

const FROM = { part: "lead", dialect: "tone", port: "out.level", seam: "f64" };
const TO = { part: "kit", dialect: "drum", port: "in.hit" };

/** A picture language: one 2-D frame whose box is the size the Program set. `counted` is told each time extent runs. @param {() => void} [counted] */
const picture = (counted) => defineGrammar(defineDialect(/** @type {any} */ ({
  name: "picture", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: {}, state: { t: "f64" }, text: () => "",
  frames: { cell: { dims: 2, note: "one cell", extent: (/** @type {any} */ r) => { counted?.(); return { min: [0, 0], max: [r.size, r.size] }; } } },
})), { root: "picture", constructs: { picture: { opens: [name()], slots: { size: { kind: "decl", args: [data("number")], once: true, required: true } } } } });

const UI = { views: { face: { render: "./face.js", frame: "cell" } } };
const RUNTIME = { clock: () => ({ demand: true }), init: () => ({}), step: (/** @type {any} */ s) => s };

// ---- the kit's letters, and both sides ----

test("a kit-owned Grammar's checks report the kit's letters, with from and to, from a slot's, a construct's and the root's", () => {
  let line = 0;
  const mix = router({
    route: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.warn("S206", "a masked rename", { from: FROM, tip: "set it" }),
    check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.error("S201", "seams do not fit", { at: { slot: "route" }, from: FROM, to: TO }),
  }, defineKitGrammar);
  const lead = tone()("lead");
  const b = /** @type {any} */ (mix("mix")).instrument(lead); line = here() + 1;
  b.route("r", lead.in.note);
  const ds = b.check();
  assert.deepEqual(ds.map((/** @type {any} */ d) => [d.code, d.severity, d.loc.start.line]), [["S206", "warning", line], ["S201", "error", line]]);
  assert.deepEqual([ds[0].from, "to" in ds[0], ds[0].tip], [FROM, false, "set it"]);
  assert.deepEqual([ds[1].from, ds[1].to], [FROM, TO]);
  const built = run(() => { const l = tone()("lead"); return /** @type {any} */ (mix("mix")).instrument(l).route("r", l.in.note); });
  assert.deepEqual(built.diagnostics.map((/** @type {any} */ d) => [d.code, d.from, d.to]), [["S206", FROM, undefined], ["S201", FROM, TO]]);
});

test("a kit-owned Grammar's code is still a letter and three digits; its warning alone stops nothing", () => {
  const bad = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.error("S1", "short") }, defineKitGrammar);
  assert.throws(() => /** @type {any} */ (bad("mix")).check(), /three digits/);
  const warns = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.warn("S121", "one key, two Controls") }, defineKitGrammar);
  assert.equal(/** @type {any} */ (warns("mix")).build().name, "mix");
});

test("a package's Grammar keeps its own letter and carries no sides, however defineGrammar is called", () => {
  for (const define of [defineGrammar, (/** @type {any} */ d, /** @type {any} */ g) => /** @type {any} */ (defineGrammar)(d, g, true)]) {
    const kits = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.error("S201", "seams") }, define);
    assert.throws(() => /** @type {any} */ (kits("mix")).check(), /own letter/);
    const own = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.error("R001", "mine", { from: FROM, to: TO }) }, define);
    const [d] = /** @type {any} */ (own("mix")).check();
    assert.deepEqual([d.code, "from" in d, "to" in d], ["R001", false, false]);
  }
});

test("a part named page is any Grammar's to take, and a kit-owned root check refuses it at its call", () => {
  const plain = tone()("page");
  assert.deepEqual(/** @type {any} */ (router()("mix")).instrument(plain).check(), []);
  let line = 0;
  const strict = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => {
    for (const n of Object.keys(ctx.programs)) if (n === "page") ctx.error("S102", "a part may not be named page", { at: { slot: "instrument", name: n } });
  } }, defineKitGrammar);
  const b = /** @type {any} */ (strict("mix")).instrument(tone()("lead")); line = here() + 1;
  b.instrument(tone()("page"));
  const ds = b.check();
  assert.deepEqual(codes(ds), ["S102"]);
  assert.equal(ds[0].loc.start.line, line);
});

// ---- held(ctx) ----

test("held(ctx) gives each held Program's built record and what its builder registered, or null", () => {
  /** @type {any} */
  let seen;
  /** @type {any} */
  let extent;
  const doc = layout({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { seen = held(ctx); extent = ctx.programs.art.frame.cell.extent.max; } }, defineKitGrammar);
  const art = picture();
  const bare = tone();
  const ui = defineUI(art, UI);
  const runtime = defineRuntime(art, RUNTIME);
  const b = /** @type {any} */ (doc("doc")).shows(art("art").size(12)).shows(bare("lead"));
  assert.deepEqual(b.check(), []);
  assert.deepEqual(Object.keys(seen), ["art", "lead"]);
  assert.deepEqual(Object.keys(seen.art), ["record", "ui", "runtime"]);
  assert.equal(seen.art.record.size, 12);
  assert.equal(seen.art.ui, ui);
  assert.equal(seen.art.runtime, runtime);
  assert.deepEqual([seen.lead.record.name, seen.lead.ui, seen.lead.runtime], ["lead", null, null]);
  assert.deepEqual(extent, [12, 12]);
});

test("the latest defineUI and defineRuntime on a builder win, a refused one changes nothing, and two builders stay apart", () => {
  /** @type {any} */
  let seen;
  const mix = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { seen = held(ctx); } }, defineKitGrammar);
  const one = picture();
  const two = picture();
  defineUI(one, UI);
  defineRuntime(one, RUNTIME);
  const ui = defineUI(one, { views: { page: { render: "./page.js" } } });
  const runtime = defineRuntime(one, { ...RUNTIME, clock: () => ({ frame: true }) });
  assert.throws(() => defineUI(one, /** @type {any} */ ({ nothing: 1 })), DefinitionError);
  assert.throws(() => defineRuntime(one, /** @type {any} */ ({ ...RUNTIME, step: 3 })), DefinitionError);
  assert.deepEqual(/** @type {any} */ (mix("mix")).instrument(one("a").size(1)).instrument(two("b").size(2)).check(), []);
  assert.equal(seen.a.ui, ui);
  assert.equal(seen.a.runtime, runtime);
  assert.deepEqual([seen.b.ui, seen.b.runtime], [null, null]);
});

test("held(ctx)'s record is the one run gives, built once however many Programs hold the held one", () => {
  /** @type {Record<string, any>} */
  const seen = {};
  let extents = 0;
  const check = (/** @type {any} */ r, /** @type {any} */ ctx) => { seen[r.name] = held(ctx); };
  const mix = router({ check }, defineKitGrammar);
  const art = picture(() => extents++);
  const t = tone();
  const voiced = (/** @type {string} */ n) => /** @type {any} */ (t(n)).voice("v", { ratio: 1 });
  const built = run(() => {
    const a = art("art").size(4);
    const inner = /** @type {any} */ (mix("inner")).instrument(a);
    return /** @type {any} */ (mix("mix")).instrument(inner).instrument(a).instrument(voiced("x")).instrument(voiced("y"));
  });
  assert.deepEqual(built.diagnostics, []);
  assert.equal(extents, 1);
  assert.equal(seen.mix.art.record, built.programs.art.record);
  assert.equal(seen.inner.art.record, built.programs.art.record);
  assert.equal(seen.mix.inner.record, built.programs.inner.record);
  assert.deepEqual(Object.keys(seen.mix), ["inner", "art", "x", "y"], "only what it holds itself");
  assert.equal(siteOf(seen.mix.x.record, "arg.x.voice#0:1.ratio")?.calls, 2, "counted across the file's Programs");
});

test("a slot's check reads by held(ctx) what ctx.programs shows it, and no other ctx does", () => {
  /** @type {any} */
  let seen;
  const doc = layout({ view: (/** @type {any} */ _, /** @type {any} */ ctx) => { seen = [Object.keys(held(ctx)), Object.keys(ctx.programs)]; } }, defineKitGrammar);
  const art = picture();
  defineUI(art, UI);
  const shown = art("art").size(4);
  const later = art("later").size(5);
  assert.deepEqual(/** @type {any} */ (doc("doc")).shows(shown).place(shown.view.face).shows(later).check(), []);
  assert.deepEqual(seen, [["art"], ["art"]]);
  assert.throws(() => held(/** @type {any} */ ({ programs: {} })), TypeError);
});

test("a check's ctx has no key that leads a package to a held record", () => {
  /** @type {any} */
  let keys;
  const mix = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { keys = Reflect.ownKeys(ctx); } });
  assert.deepEqual(/** @type {any} */ (mix("mix")).instrument(tone()("lead")).check(), []);
  assert.deepEqual(keys, ["program", "state", "programs", "nodes", "error", "warn"]);
});

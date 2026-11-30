// What a language that holds Programs needs of its checks: ctx.warn, more of a port and a frame in ctx.programs, and
// each held Program lowered. The holders are fixtures/holders.js's router; the held languages are those and a picture
// language here, whose frames depend on its record and whose lambda can fail to lower.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, exact, name, data, lambda, run, BuildError } from "../index.js";
import { tone, drum, router } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);
/** The line this is called on. */
const here = () => Number(/:(\d+):\d+\)?$/.exec(String(new Error().stack).split("\n")[2])?.[1]);
/** @param {any} b @returns {any[]} */
const errors = (b) => b.check().filter((/** @type {any} */ d) => d.severity === "error");

/** A picture language: one frame whose box is the size the Program set, one with no extent, an edge between two, and a lambda. @param {{ edges?: any }} [more] */
const picture = (more = {}) => defineGrammar(defineDialect(/** @type {any} */ ({
  name: "picture", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: { shade: { params: ["f64"], returns: "f64", space: "plain" } }, state: { t: "f64" }, text: () => "",
  frames: {
    cell: { dims: 2, note: "one cell", extent: (/** @type {any} */ r) => ({ min: [0, 0], max: [r.size, r.size] }) },
    px: { dims: 2, note: "one pixel" },
  },
  edges: more.edges ?? (() => [{ from: "cell", to: "px", scale: 16, offset: [8, 4] }]),
})), {
  root: "picture",
  constructs: { picture: { opens: [name()], slots: {
    size: { kind: "decl", args: [data("number")], once: true, required: true },
    shade: { kind: "decl", args: [lambda("shade")] },
  } } },
});

// ---- ctx.warn ----

test("ctx.warn reports a warning from a slot's check, a construct's and the root's, and stops nothing", () => {
  let at = 0;
  const mix = router({
    check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.warn("R001", "nothing is tapped", "add a .tap"),
    route: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.warn("R002", "a route with no data", { tip: "give it data", arg: 0 }),
  });
  const lead = tone()("lead");
  const b = /** @type {any} */ (mix("mix")).instrument(lead); at = here() + 1;
  b.route("r", lead.in.note);
  const ds = b.check();
  assert.deepEqual(ds.map((/** @type {any} */ d) => [d.code, d.severity]), [["R002", "warning"], ["R001", "warning"]]);
  assert.equal(ds[0].loc.start.line, at);
  assert.equal(ds[0].tip, "give it data");
  assert.equal(ds[1].tip, "add a .tap");
  assert.doesNotThrow(() => b.build());
  const built = /** @type {any} */ (run(() => { const l = tone()("lead"); return /** @type {any} */ (mix("mix")).instrument(l).route("r", l.in.note); }));
  assert.equal(built.record.name, "mix");
  assert.deepEqual(codes(built.diagnostics), ["R002", "R001"]);
});

test("ctx.warn takes `at` and `suggest` as ctx.error does, and refuses a code the kit keeps", () => {
  let line = 0;
  const mix = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.warn("R003", "this tempo", { at: { slot: "tempo" } }) });
  const b = /** @type {any} */ (mix("mix")); line = here() + 1;
  b.tempo(1);
  assert.equal(b.check()[0].loc.start.line, line);
  const bad = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.warn("S001", "the kit's letter") });
  assert.throws(() => /** @type {any} */ (bad("mix")).check(), /own letter/);
  const named = router({ tap: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.warn("R004", "which", { arg: 0, suggest: ["soft"] }) });
  const lead = tone()("lead");
  assert.equal(errors(/** @type {any} */ (named("mix")).instrument(lead).tap(lead.out.done)).length, 0);
});

test("a slot's check that only warns does not stop the param's own check", () => {
  const g = defineGrammar(defineDialect(/** @type {any} */ ({ name: "knob", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, state: { t: "f64" }, text: () => "", objects: { Params: { label: "the params ($)", members: {} } }, globals: { $: "Params" }, params: { object: "Params", name: "$" } })), {
    root: "knob", params: { slot: "param" },
    constructs: { knob: { opens: [name()], slots: { param: { kind: "decl", args: [name("param"), data({ value: "number", "max?": "number" })], as: "params", check: (/** @type {any} */ _, /** @type {any} */ ctx) => ctx.warn("R005", "a param") } } } },
  });
  assert.deepEqual(codes(/** @type {any} */ (g("k")).param("n", { value: 5, max: 1 }).check()), ["R005", "B004"]);
});

// ---- required, default and delivery on an input ----

test("an input of a held Program says required, default and delivery; an output says none of them", () => {
  /** @type {any} */
  let seen;
  const mix = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { seen = JSON.parse(JSON.stringify(ctx.programs)); } });
  const lead = tone()("lead");
  assert.deepEqual(errors(/** @type {any} */ (mix("mix")).instrument(lead)), []);
  const { in: inputs, out } = seen.lead;
  assert.deepEqual([inputs.gain.required, inputs.gain.default, "delivery" in inputs.gain], [false, 1, false]);
  assert.deepEqual([inputs.mode.required, inputs.mode.default], [false, "soft"]);
  assert.deepEqual([inputs.note.required, inputs.note.delivery, "default" in inputs.note], [false, "reliable", false]);
  for (const p of Object.values(out)) assert.deepEqual(["required", "default", "delivery"].filter((k) => k in /** @type {any} */ (p)), []);
});

test("a required value input says so and has no default to read (D037), and keepLast comes as written", () => {
  const strictIn = defineGrammar(defineDialect(/** @type {any} */ ({
    name: "gate", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, state: { t: "f64" }, text: () => "",
    objects: { In: { label: "the inputs (inp)", members: {} } }, globals: { inp: "In" }, inputs: { object: "In", name: "inp" },
    ports: { in: { width: { seam: "f64", required: true }, hit: { seam: "Event<{ n: f64 }>", delivery: { keepLast: 4 }, note: "a hit" } } },
  })), { root: "gate", constructs: { gate: { opens: [name()] } } });
  /** @type {any} */
  let seen;
  const mix = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => {
    seen = [ctx.programs.g.in.width.required, JSON.parse(JSON.stringify(ctx.programs.g.in.hit.delivery))];
    void ctx.programs.g.in.width.default;
  } });
  const ds = errors(/** @type {any} */ (mix("mix")).instrument(strictIn("g")));
  assert.deepEqual(seen, [true, { keepLast: 4 }]);
  assert.deepEqual(codes(ds), ["D037"]);
});

// ---- extent and edges ----

test("a frame's extent is that of the Program as it is finally, and edges are the Dialect's for it", () => {
  /** @type {any} */
  let seen;
  const mix = router({ tap: (/** @type {any} */ _, /** @type {any} */ ctx) => { seen = JSON.parse(JSON.stringify(ctx.programs.art)); } });
  const art = /** @type {any} */ (picture()("art"));
  const lead = tone()("lead");
  const b = /** @type {any} */ (mix("mix")).instrument(art).instrument(lead).tap(lead.out.done);
  art.size(12);
  assert.deepEqual(errors(b), []);
  assert.deepEqual(seen.frame, { cell: { dims: 2, extent: { min: [0, 0], max: [12, 12] } }, px: { dims: 2 } });
  assert.deepEqual(seen.edges, [{ from: "cell", to: "px", scale: [16, 16], offset: [8, 4] }]);
});

test("a part with no edges says an empty list; a frame with no extent has none to read (D037)", () => {
  /** @type {any} */
  let edges;
  const mix = router({ check: (/** @type {any} */ _, /** @type {any} */ ctx) => { edges = ctx.programs.lead.edges.length; void ctx.programs.lead.frame.hz.extent; } });
  const ds = errors(/** @type {any} */ (mix("mix")).instrument(tone()("lead")));
  assert.equal(edges, 0);
  assert.deepEqual(codes(ds), ["D037"]);
});

// ---- each held Program lowered ----

test("a held Program that does not lower is reported at its own line, once, and nothing judges the holder's use of it", () => {
  let ran = 0;
  let line = 0;
  const mix = router({ check: () => { ran++; }, tap: () => { ran++; } });
  const art = /** @type {any} */ (picture()("art")).size(4); line = here() + 1;
  art.shade((/** @type {any} */ x) => x.nothing);
  const lead = tone()("lead");
  const inner = /** @type {any} */ (mix("inner")).instrument(art);
  const b = /** @type {any} */ (mix("mix")).instrument(inner).instrument(art).instrument(lead).route("r", lead.in.note).tap(art.out.missing);
  const ds = b.check();
  assert.equal(ran, 0, JSON.stringify(ds));
  assert.equal(ds.length, 1, JSON.stringify(ds));
  assert.match(ds[0].code, /^L/);
  assert.equal(ds[0].severity, "error");
  assert.equal(ds[0].loc.start.line, line);
  assert.match(ds[0].file, /holder-additions\.test\.js$/);
  assert.match(ds[0].lambda.src, /x\.nothing/);
  assert.throws(() => b.build(), BuildError);
  const built = /** @type {any} */ (run(() => { const a = /** @type {any} */ (picture()("art")).size(4).shade((/** @type {any} */ x) => x.nothing); return /** @type {any} */ (mix("mix")).instrument(a); }));
  assert.equal(built.record, null);
});

test("a Dialect's refusal found when lowering (D030) stops the holder too; a Program that lowers does not", () => {
  const bad = picture({ edges: () => [{ from: "cell", to: "nowhere" }] });
  let ran = 0;
  const mix = router({ check: () => { ran++; } });
  const ds = errors(/** @type {any} */ (mix("mix")).instrument(/** @type {any} */ (bad("art")).size(4)));
  assert.deepEqual(codes(ds), ["D030"]);
  assert.equal(ran, 0);
  const fine = /** @type {any} */ (picture()("art2")).size(4).shade((/** @type {number} */ x) => x * 2);
  assert.deepEqual(errors(/** @type {any} */ (mix("mix")).instrument(fine).instrument(drum()("kit").pad("kick", { tune: 1 }))), []);
  assert.equal(ran, 1);
});

test("a lowering error in a held Program's helper is at that Program's opening, with the helper's source", () => {
  let ran = 0;
  let line = 0;
  const mix = router({ check: () => { ran++; } });
  const g = picture(); line = here() + 1;
  const art = /** @type {any} */ (g("art")).size(4);
  art.shade("(x) => off(x)");
  const off = (/** @type {any} */ x) => x.nothing;
  const ds = /** @type {any} */ (mix("mix")).instrument(art).check({ scope: { off }, sources: { off: String(off) } });
  assert.equal(ran, 0, JSON.stringify(ds));
  assert.deepEqual(codes(ds), ["L002"]);
  assert.equal(ds[0].loc.start.line, line);
  assert.match(ds[0].lambda.src, /x\.nothing/);
});

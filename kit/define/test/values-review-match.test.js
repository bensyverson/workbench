// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Review probes for 5f2922a's call-time matching (rev-match): program() and handle() arguments, ref() of a program()
// namespace, the matcher's memo under kit values, where the specs may stand, and B016, B017, B021, with the tests of the
// fixes. A skipped probe is a filed finding's red test; the "sound:" tests close gaps a mutation run of held-programs.test.js found.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, exact, name, ref, data, oneOf, listOf, program, handle, lambda, run } from "../index.js";
import { tone, router, layout } from "../fixtures/holders.js";

/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
/** @param {any} b */
const errors = (b) => b.check().filter((d) => d.severity === "error");
const holderDialect = () => defineDialect({ name: "holder", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "" });
/** A holder that takes Programs in two namespaces, `part` and `other`, plus the slots given. */
const holder = (slots, shapes = {}) => defineGrammar(holderDialect(), { root: "holder", shapes, constructs: { holder: { opens: [name()], slots: { part: { kind: "decl", args: [program("part")] }, other: { kind: "decl", args: [program("other")] }, ...slots } } } });
/** @param {Record<string, any>} def @returns {string} the D011 messages defineGrammar refuses it with, or "" */
const refused = (def) => { try { defineGrammar(holderDialect(), def); } catch (e) { assert.ok(e instanceof DefinitionError); return e.message; } return ""; };

// ---- a oneOf of handles, or of Program refs, whose forms differ only in what the matcher does not judge ----

test("D011: a oneOf whose forms differ only in who holds what they name is refused at definition", () => {
  const slots = (shape, shapes = {}) => ({ root: "holder", shapes, constructs: { holder: { opens: [name()], slots: { part: { kind: "decl", args: [program("part")] }, other: { kind: "decl", args: [program("other")] }, row: { kind: "decl", args: [name("row")] }, col: { kind: "decl", args: [name("col")] }, to: { kind: "decl", args: [data(shape)] } } } } });
  const part = handle("in", { of: "part" }), other = handle("in", { of: "other" });
  for (const [what, def] of Object.entries({
    handles: slots(oneOf(part, other)),
    "kinds that overlap": slots(oneOf(handle(["in", "out"], { of: "part", kind: "event" }), handle("in", { of: "other" }))),
    refs: slots(oneOf(ref("part"), ref("other"))),
    "under a key": slots(oneOf({ at: part, "n?": "number" }, { at: other, "n?": "number" })),
    "in a list": slots(oneOf(listOf(part), listOf(other))),
    "through a name and a oneOf inside": slots(oneOf("end", oneOf("number", other)), { end: part }),
  })) assert.match(refused(def), /D011[^\n]*only in which Programs/, what);
  for (const [what, def] of Object.entries({
    "kinds apart": slots(oneOf(handle("in", { of: "part", kind: "event" }), handle("in", { of: "other", kind: "value" }))),
    "sides apart": slots(oneOf(part, handle("out", { of: "other" }))),
    "keys apart": slots(oneOf({ a: part }, { b: other })),
    "one holder": slots(oneOf(part, handle("out", { of: "part" }), "number")),
    "plain name refs": slots(oneOf(ref("row"), ref("col"))),
  })) assert.equal(refused(def), "", what);
});

test("a oneOf of two handle() forms told apart by `kind` takes a value input in the value form", () => {
  const g = holder({ to: { kind: "decl", args: [data(oneOf(handle("in", { of: "part", kind: "event" }), handle("in", { of: "part", kind: "value" })))] } });
  const a = tone()("a");
  assert.deepEqual(codes(errors(g("h").part(a).to(a.in.gain))), []);
  const b = tone()("b");
  assert.deepEqual(codes(errors(g("h").part(b).to(b.in.note))), [], "and the event form still takes an Event input");
  const only = holder({ to: { kind: "decl", args: [data(oneOf(handle("in", { of: "part", kind: "event" }), "number"))] } });
  const c = tone()("c");
  const ds = errors(only("h").part(c).to(c.in.gain));
  assert.deepEqual(codes(ds), ["B003"], "where no form takes the kind, the refusal is the kind's, as without a oneOf");
  assert.match(ds[0].message, /this takes an Event input/);
});

// ---- the memo, under kit values: a handle and a builder chain are shared objects the author cannot copy ----

const TREE = (leaf) => ({
  block: oneOf("section", "aside", "figure", "leaf"),
  leaf,
  section: { "title?": "string", "body?": listOf("block") },
  aside: { "note?": "string", "body?": listOf("block") },
  figure: { "src?": "string", "body?": listOf("block") },
});
const tree = (leaf) => defineGrammar(holderDialect(), { root: "doc", shapes: TREE(leaf), constructs: { doc: { opens: [name()], slots: { part: { kind: "decl", args: [program("part")] }, body: { kind: "decl", args: [data("block")], once: true } } } } });
/** @param {number} n @param {unknown} leaf */
const nested = (n, leaf) => { let v = leaf; for (let i = 0; i < n; i++) v = { body: [v] }; return v; };

test("one handle named twice in a tree of names that share a key is matched once per place", () => {
  const g = tree(handle("in", { of: "part" }));
  const a = tone()("a");
  const started = performance.now();
  assert.deepEqual(codes(g("d").part(a).body(nested(9, { body: [a.in.note, a.in.note] })).check()), []);
  assert.ok(performance.now() - started < 300, `matching took ${(performance.now() - started).toFixed(0)} ms`);
});

test("one Program named twice by ref() under a named shape is matched once per place", () => {
  const g = tree(ref("part"));
  const a = tone()("a");
  const started = performance.now();
  assert.deepEqual(codes(g("d").part(a).body(nested(9, { body: [a, a] })).check()), []);
  assert.ok(performance.now() - started < 300, `matching took ${(performance.now() - started).toFixed(0)} ms`);
});

// ---- a handle read as a value in a holder's code ----

test("a handle compared or put in a template in a holder's code is refused (S301), as kit/API.md says", { skip: "filed already as G30fik row 8 (kit/define reports a handle's value read at .check()); until then kit/API.md's 'is refused (S301)' claims more than kit/define does: only kit/compose reads valueReadsOf" }, () => {
  const lead = tone()("lead");
  const compared = errors(router()("mix").instrument(lead).route("r", lead.in.note, { pitch: lead.in.gain > 0 ? 1 : 2 }));
  assert.deepEqual(codes(compared), ["S301"]);
  const again = tone()("lead");
  const templated = errors(router()("mix").instrument(again).route("r", again.in.note, { label: `${again.in.gain}` }));
  assert.deepEqual(codes(templated), ["S301"]);
});

// ---- B017, B020 and B021 in a file of several Programs ----

test("B017 in a file of several Programs names the Program the code meant to return, not the first it opened", () => {
  const t = tone(), r = router();
  const built = run(() => { const lead = t("lead"); const mix = r("mix").instrument(lead); return { program: mix }; });
  assert.deepEqual(codes(built.diagnostics), ["B017"]);
  assert.match(built.diagnostics[0].message, /router 'mix'/);
});

test("a file that returns the Program another one holds is told so, not that the holder was never handed over", () => {
  const t = tone(), r = router();
  const built = run(() => { const lead = t("lead"); r("mix").instrument(lead); return lead; });
  assert.equal(built.diagnostics.length, 1);
  assert.match(built.diagnostics[0].message, /returns/);
  assert.match(`${built.diagnostics[0].message} ${built.diagnostics[0].tip}`, /return.*mix/);
});

test("B021's tip does not tell the author to declare a param on a returned Program whose language has no params", () => {
  const t = tone(), l = layout();
  const built = run(($) => { const lead = t("lead").param("cutoff", { value: 1 }); return l("doc").shows(lead).margin({ top: $.cutoff }); });
  assert.deepEqual(codes(built.diagnostics), ["B021"]);
  assert.doesNotMatch(built.diagnostics[0].tip, /declare 'cutoff' on the Program the file returns/);
});

test("lower() reads a program() slot's later arguments: a lambda after the Program is lowered at its address", () => {
  const dialect = defineDialect({ name: "mapper", numberType: "f64", spaces: { row: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: { each: { params: ["f64"], returns: "f64", space: "row" } }, text: () => "" });
  const g = defineGrammar(dialect, { root: "mapper", constructs: { mapper: { opens: [name()], slots: { of: { kind: "decl", args: [program("part"), data("number"), lambda("each")] } } } } });
  const record = g("m").of(tone()("a"), 2, (x) => x + 1).of(tone()("b"), 3, (x) => x * 2).build();
  const out = g.lower(record);
  assert.deepEqual(out.diagnostics, []);
  assert.deepEqual(out.lambdas.map((l) => [l.ref.id, l.src]), [["m.of#0", "(x) => x + 1"], ["m.of#1", "(x) => x * 2"]]);
});

// ---- sound: gaps the mutation run of held-programs.test.js found (each test kills a mutant that survived it) ----

test("sound: a handle inside a oneOf is judged like any other: a Program not held, a member it lacks", () => {
  const g = holder({ to: { kind: "decl", args: [data(oneOf(handle("in", { of: "part" }), "number"))] } });
  const a = tone()("a"), b = tone()("b");
  assert.deepEqual(codes(errors(g("h").part(a).to(b.in.note))), ["B003"], "a Program not held");
  const c = tone()("c");
  assert.deepEqual(codes(errors(g("h").part(c).to(c.in.nope))), ["B003"], "a member the part lacks");
  const d = tone()("d");
  assert.deepEqual(codes(errors(g("h").part(d).to(d.in.note).to(3))), []);
});

test("sound: a handle of a Program held in another namespace than `of` is refused (B003)", () => {
  const g = holder({ to: { kind: "decl", args: [handle("in", { of: "part" })] } });
  const a = tone()("a"), b = tone()("b");
  const ds = errors(g("h").part(a).other(b).to(b.in.note));
  assert.deepEqual(codes(ds), ["B003"]);
  assert.match(ds[0].message, /no part 'b'/);
});

test("sound: D011 for program(\"in\"), a side named twice, and an `of` no program() declares in a shape or an opening", () => {
  const slots = (more, extra = {}) => ({ root: "holder", ...extra, constructs: { holder: { opens: [name()], slots: { part: { kind: "decl", args: [program("part")] }, ...more } } } });
  assert.match(refused(slots({ p: { kind: "decl", args: [program("in")] } })), /program\("in"\)/);
  assert.match(refused(slots({ w: { kind: "decl", args: [handle(["out", "out"], { of: "part" })] } })), /named once/);
  assert.match(refused(slots({}, { shapes: { end: handle("in", { of: "prat" }) } })), /"prat".*Did you mean 'part'/, "a named shape no slot uses yet");
  assert.match(refused({ root: "holder", constructs: { holder: { opens: [name()], slots: { part: { kind: "decl", args: [program("part")] } } }, sub: { parent: "holder", opens: [name("sub"), handle("in", { of: "prat" })] } } }), /"prat"/);
});

test("sound: text of a param or a view handle gets the fix to write the handle", () => {
  const lead = tone()("lead");
  const ds = errors(router()("mix").instrument(lead).tap("lead.param.cutoff"));
  assert.deepEqual(codes(ds), ["B004"]);
  assert.equal(ds[0].fix, ".tap(lead.param.cutoff)");
});

test("sound: a Program handed to itself is told so directly, not only as a ring", () => {
  const self = router()("mix");
  const ds = errors(self.instrument(self));
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /cannot hold itself/);
});

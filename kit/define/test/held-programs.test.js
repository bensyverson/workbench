// A Program and a handle as argument values (program(), handle(), ref() of a program() namespace), what the kit
// checks at the call, a held Program's own diagnostics, and ctx.programs. The languages are fixtures/holders.js's: a
// router that holds instruments of two languages, and a layout that holds typefaces.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, BuildError, DEFINE_CODES, exact, name, ref, data, opt, rest, program, handle, seamProblem } from "../index.js";
import { valueReadsOf } from "../handles.js";
import { programOf } from "../grammar.js";
import { tone, drum, router, face, layout } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);
/** The line this is called on. */
const here = () => Number(/:(\d+):\d+\)?$/.exec(String(new Error().stack).split("\n")[2])?.[1]);
/** @param {any} b @returns {any[]} */
const errors = (b) => b.check().filter((/** @type {any} */ d) => d.severity === "error");
/** A lead and a kit, built, and a router that holds neither yet. @returns {{ lead: any, kit: any, mix: any }} */
const three = (checks = {}) => ({ lead: tone()("lead").voice("a", { ratio: 1 }).param("cutoff", { value: 2 }), kit: drum()("kit").pad("kick", { tune: 1 }), mix: router(checks)("mix") });

test("program() takes a builder chain, declares its name, and the record keeps the name and the Dialect only", () => {
  const { lead, kit, mix } = three();
  const record = mix.instrument(kit).lead(lead, { octave: 1 }).build();
  assert.deepEqual(JSON.parse(JSON.stringify(record)), {
    name: "mix", params: {}, instrument: { kit: { dialect: "drum" } }, lead: { lead: [{ dialect: "tone" }, { octave: 1 }] }, route: {}, tap: [], level: [],
  });
  assert.doesNotMatch(JSON.stringify(record), /ratio|tune/, "a held Program's record is not in its holder's");
  assert.deepEqual(router().lower(record).diagnostics, [], "the record is read again when it lowers");
});

test("B004: a program() argument that is not a builder chain, each with what to pass", () => {
  for (const bad of ["lead", 3, { dialect: "tone" }, three().lead.in.note, three().lead.out, undefined]) {
    const { mix } = three();
    const ds = errors(mix.instrument(bad));
    assert.deepEqual(codes(ds), ["B004"], String(JSON.stringify(bad)));
    assert.match(ds[0].message, /Program/);
    assert.match(ds[0].tip, /builder|chain/);
  }
});

test("B004: program(ns, { dialect }) refuses a Program of another language, naming both; without it any language fits", () => {
  const { kit, lead, mix } = three();
  const ds = errors(mix.lead(kit));
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /'kit'.*drum.*tone/);
  const ok = three();
  assert.deepEqual(errors(ok.mix.instrument(ok.kit).instrument(ok.lead)), []);
  assert.deepEqual(errors(three().mix.lead(lead)), []);
});

test("B002 and B004: a held Program's name is unique among the Programs held, an identifier, and not the holder itself", () => {
  const { lead, mix } = three();
  const again = errors(mix.instrument(lead).instrument(lead));
  assert.deepEqual(codes(again), ["B002"]);
  const twin = three();
  assert.deepEqual(codes(errors(twin.mix.instrument(twin.lead).lead(tone()("lead")))), ["B002"], "another Program of one name");
  const dashed = errors(three().mix.instrument(tone()("my-lead")));
  assert.deepEqual(codes(dashed), ["B004"]);
  assert.match(dashed[0].message, /'my-lead'.*identifier/);
  const self = router()("mix");
  const own = errors(self.instrument(self));
  assert.deepEqual(codes(own), ["B004"]);
  assert.match(own[0].message, /itself/);
});

test("handle() takes a handle at the top of args and inside a shape; its record form is { part, side, name }", () => {
  const { lead, kit, mix } = three();
  const record = mix.instrument(lead).instrument(kit)
    .route("r1", lead.in.note, { pitch: 60 }).route("r2", kit.in.hit)
    .tap(lead.out.done).tap(lead.param.cutoff).level(lead.in.gain, 0.5)
    .plan({ steps: [{ to: kit.in.hit, at: 1 }, { to: lead.in.gain }] })
    .build();
  assert.deepEqual(record.route, { r1: [{ part: "lead", side: "in", name: "note" }, { pitch: 60 }], r2: [{ part: "kit", side: "in", name: "hit" }] });
  assert.deepEqual(record.tap, [{ part: "lead", side: "out", name: "done" }, { part: "lead", side: "param", name: "cutoff" }]);
  assert.deepEqual(record.plan, { steps: [{ to: { part: "kit", side: "in", name: "hit" }, at: 1 }, { to: { part: "lead", side: "in", name: "gain" } }] });
  assert.equal(JSON.stringify(record), JSON.stringify(JSON.parse(JSON.stringify(record))), "the record is plain data");
  assert.deepEqual(router().lower(record).diagnostics, []);
});

test("B004: a handle() argument that is not a handle; text gets the fix to write the handle", () => {
  const text = three();
  const t = errors(text.mix.instrument(text.lead).tap("lead.out.done"));
  assert.deepEqual(codes(t), ["B004"]);
  assert.equal(t[0].fix, ".tap(lead.out.done)");
  assert.match(t[0].tip, /lead\.out\.done/);
  for (const bad of [(/** @type {any} */ p) => p, (/** @type {any} */ p) => p.out, () => 3, () => ({ part: "lead", side: "out", name: "done" })]) {
    const { lead, mix } = three();
    const ds = errors(mix.instrument(lead).tap(bad(lead)));
    assert.deepEqual(codes(ds), ["B004"]);
    assert.match(ds[0].message, /handle/);
  }
  const inside = three();
  const deep = errors(inside.mix.instrument(inside.lead).plan({ steps: [{ to: "lead.in.note" }] }));
  assert.deepEqual(codes(deep), ["B004"]);
  assert.match(deep[0].message, /key 'steps', item 1, key 'to'/);
});

test("B004: a handle of a side the place does not take, naming both", () => {
  const { lead, mix } = three();
  const ds = errors(mix.instrument(lead).tap(lead.in.note).route("r", lead.out.done));
  assert.deepEqual(codes(ds), ["B004", "B004"]);
  assert.match(ds[0].message, /lead\.in\.note.*in.*out or param/);
  assert.match(ds[1].message, /lead\.out\.done.*out.*takes.*in/);
  const frame = errors(layout()("doc").measure(lead.frame.hz));
  assert.deepEqual(codes(frame), ["B003"], "the side fits; the Program is not held");
});

test("B003: a handle of a Program this one does not hold, resolved forward", () => {
  const { lead, kit, mix } = three();
  const ds = errors(mix.instrument(kit).route("r", lead.in.note));
  assert.deepEqual(codes(ds), ["B003"]);
  assert.match(ds[0].message, /'lead'/);
  assert.match(ds[0].tip, /\.instrument\(lead\)|\.lead\(lead/);
  const later = three();
  assert.deepEqual(errors(later.mix.route("r", later.lead.in.note).instrument(later.lead)), [], "handed over after the call that names it");
  const twin = three();
  const other = errors(twin.mix.instrument(twin.lead).route("r", tone()("lead").in.note));
  assert.deepEqual(codes(other), ["B003"], "a Program of the same name is not the one held");
});

test("B003: a member the part's Dialect does not declare, with a did-you-mean and the members it has", () => {
  const { lead, mix } = three();
  const ds = errors(mix.instrument(lead).route("r", lead.in.noet).tap(lead.param.cutof).tap(lead.out.nothing));
  assert.deepEqual(codes(ds), ["B003", "B003", "B003"]);
  assert.match(ds[0].message, /lead.*no.*'noet'.*Did you mean 'note'/);
  assert.match(ds[0].tip, /note/);
  assert.match(ds[1].message, /'cutof'.*Did you mean 'cutoff'/);
  assert.match(ds[2].tip, /level, done/);
  const late = three();
  const early = late.lead.param.depth;
  late.lead.param("depth", { value: 1 });
  assert.deepEqual(errors(late.mix.instrument(late.lead).tap(early)), [], "a param declared after its handle was read");
});

test("B003: a member of the wrong kind, naming the kind and the members that fit", () => {
  const { lead, mix } = three();
  const ds = errors(mix.instrument(lead).route("r", lead.in.gain).level(lead.in.note, 1));
  assert.deepEqual(codes(ds), ["B003", "B003"]);
  assert.match(ds[0].message, /'gain' is a value input.*Event input.*'note'/);
  assert.match(ds[1].message, /'note' is an Event input.*value input.*'gain', 'mode'/);
});

test("ref() of a program() namespace takes the Program by value, and its record form is the name", () => {
  const body = face()("body").weight(400);
  const doc = /** @type {any} */ (layout()("doc")).face(body, { size: 12 }).page({ text: "a", inside: [{ face: body }, { text: "b", face: body }] });
  assert.deepEqual(doc.build().page, { text: "a", inside: [{ face: "body" }, { text: "b", face: "body" }] });
  assert.deepEqual(doc.build().face, { body: [{ dialect: "face" }, { size: 12 }] });
  const text = errors(/** @type {any} */ (layout()("doc")).face(body, { size: 12 }).page({ face: "body" }));
  assert.deepEqual(codes(text), ["B004"]);
  assert.match(text[0].message, /key 'face'.*Program/);
  assert.match(text[0].tip, /itself|not its name/);
  const unheld = errors(/** @type {any} */ (layout()("doc")).page({ inside: [{ face: body }] }));
  assert.deepEqual(codes(unheld), ["B003"]);
  assert.match(unheld[0].tip, /\.face\(/);
  const twin = errors(/** @type {any} */ (layout()("doc")).face(body, { size: 12 }).page({ face: face()("body").weight(400) }));
  assert.deepEqual(codes(twin), ["B003"], "a Program of the same name is not the one held");
  const { lead, mix } = three();
  assert.deepEqual(errors(mix.instrument(lead).solo(lead)), []);
});

test("an object shape and a record shape refuse a builder, a handle and a side, and still take {}", () => {
  const body = face()("body").weight(400);
  for (const bad of [body, body.out.xHeight, body.out, body.frame]) {
    for (const slot of ["margin", "gutters"]) {
      const ds = errors(/** @type {any} */ (layout()("doc"))[slot](bad));
      assert.deepEqual(codes(ds), ["B004"], slot);
      assert.match(ds[0].message, /expected an object, got (a Program|a handle|one side)/);
    }
  }
  assert.deepEqual(errors(/** @type {any} */ (layout()("doc")).margin({}).gutters({})), []);
  assert.deepEqual(errors(/** @type {any} */ (layout()("doc")).margin({ top: 1 }).gutters({ a: 2 })), []);
});

test("a held Program's own diagnostic is reported once, at its own line, and its holder is not built", () => {
  let at = 0;
  const body = (at = here(), face()("body"));
  const doc = /** @type {any} */ (layout()("doc")).face(body, { size: 12 }).page({ face: body, inside: [{ face: body }] }).measure(body.frame.em);
  const ds = doc.check();
  assert.deepEqual(codes(ds), ["B005"]);
  assert.equal(ds[0].loc.start.line, at);
  assert.match(ds[0].message, /face 'body' has no weight/);
  assert.throws(() => doc.build(), (/** @type {any} */ e) => e instanceof BuildError && e.diagnostics.length === 1 && e.code === "B005");
  body.weight(400);
  assert.deepEqual(doc.check(), []);
  assert.equal(doc.build().name, "doc");
});

test("a Program held by two holders, one of which holds the other, is checked once", () => {
  let reads = 0;
  const outer = router({ check() { reads++; } });
  const lead = tone()("lead").voice("a", { ratio: -1 });
  const inner = router()("inner").instrument(lead);
  const top = /** @type {any} */ (outer("top")).instrument(inner).instrument(lead);
  const ds = top.check();
  assert.deepEqual(codes(ds), ["B004"], "the lead's own refusal, once");
  assert.equal(reads, 0, "a check does not run while a Program it may read did not build");
  const loop = /** @type {any} */ (router()("a"));
  const back = /** @type {any} */ (router()("b")).instrument(loop);
  const round = errors(loop.instrument(back));
  assert.deepEqual(codes(round), ["B004"]);
  assert.match(round[0].message, /holds itself|holds it/);
});

test("ctx.programs gives a held Program's ports as data and no record", () => {
  /** @type {any} */
  let seen = null;
  const { lead, kit, mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { seen = ctx.programs; } });
  assert.deepEqual(mix.instrument(lead).instrument(kit).check(), []);
  assert.deepEqual(Object.keys(seen), ["lead", "kit"]);
  assert.deepEqual(Object.keys(seen.lead), ["name", "dialect", "out", "in", "frame", "edges", "param", "view"]);
  assert.equal("record" in seen.lead, false);
  assert.equal(seen.lead.name, "lead");
  assert.equal(seen.kit.dialect, "drum");
  assert.deepEqual(JSON.parse(JSON.stringify(seen.lead.in.note)), {
    seam: "Event<{ pitch: f64, velocity: f64 = 1, at: point1@hz = 440 }>", kind: "event", note: "one note to sound", required: false, delivery: "reliable",
    fields: { pitch: { type: "f64" }, velocity: { type: "f64", default: 1 }, at: { type: "point1@hz", default: 440 } },
  });
  assert.deepEqual(JSON.parse(JSON.stringify(seen.kit.in.hit.fields.pad)), { type: "'kick' | 'snare'", options: ["kick", "snare"] });
  assert.equal(seen.lead.in.gain.kind, "value");
  assert.equal("fields" in seen.lead.in.gain, false);
  assert.deepEqual(Object.keys(seen.lead.out), ["level", "done"]);
  assert.deepEqual(JSON.parse(JSON.stringify(seen.lead.frame)), { hz: { dims: 1 } });
  assert.deepEqual(JSON.parse(JSON.stringify(seen.lead.param)), { cutoff: { value: 2 } });
});

test("D037: a check's read of a name ctx.programs does not have is refused with the names there are, never undefined", () => {
  assert.match(DEFINE_CODES.D037, /ctx\.programs/);
  /** @type {Array<[string, (p: any) => unknown, RegExp]>} */
  const reads = [
    ["a part", (p) => p.bass, /ctx\.programs has no 'bass'.*lead, kit/],
    ["a side's member", (p) => p.lead.in.noet, /ctx\.programs\.lead\.in has no 'noet'.*Did you mean 'note'.*note, gain, mode/],
    ["a key", (p) => p.lead.record, /ctx\.programs\.lead has no 'record'.*name, dialect, out, in, frame, edges, param, view/],
    ["a key only some ports have", (p) => p.lead.in.gain.fields, /ctx\.programs\.lead\.in\.gain has no 'fields'/],
    ["a field", (p) => p.lead.in.note.fields.pich, /fields has no 'pich'.*pitch, velocity, at/],
    ["a field's default", (p) => p.lead.in.note.fields.pitch.default, /pitch has no 'default'.*type/],
  ];
  for (const [what, read, message] of reads) {
    let after = false;
    const { lead, kit, mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { read(ctx.programs); after = true; } });
    const ds = mix.instrument(lead).instrument(kit).check();
    assert.deepEqual(codes(ds), ["D037"], what);
    assert.match(ds[0].message, message, what);
    assert.match(ds[0].file, /held-programs\.test\.js$/, "at the Grammar's check");
    assert.equal(after, false, "the check stops");
  }
  const caught = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { try { void ctx.programs.bass; } catch { /* a check that hides it */ } } });
  assert.deepEqual(codes(caught.mix.instrument(caught.lead).check()), ["D037"], "a refusal the check caught still stands");
  const fine = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { if ("bass" in ctx.programs || "fields" in ctx.programs.lead.in.gain) throw new Error("no"); JSON.stringify(ctx.programs); } });
  assert.deepEqual(fine.mix.instrument(fine.lead).check(), [], "in, Object.keys and JSON.stringify are not reads by name");
  const thrown = three({ check() { throw new RangeError("the check's own bug"); } });
  assert.throws(() => thrown.mix.check(), RangeError, "any other throw still escapes, as before");
});

test("a slot's check sees the Programs handed over before its call and those its own arguments name; the root's sees all", () => {
  /** @type {string[][]} */
  const saw = [];
  const { lead, kit, mix } = three({ tap(/** @type {any} */ _c, /** @type {any} */ ctx) { saw.push(Object.keys(ctx.programs)); }, check(/** @type {any} */ _r, /** @type {any} */ ctx) { saw.push(["root", ...Object.keys(ctx.programs)]); } });
  mix.tap(kit.out.beat).instrument(lead).tap(lead.out.done).instrument(kit);
  assert.deepEqual(saw, [], "a check with a Program to read waits for the whole Program");
  assert.deepEqual(mix.check(), []);
  assert.deepEqual(saw, [["kit"], ["lead"], ["root", "lead", "kit"]]);
});

test("a slot's check reads what its handle names, and is not run for a handle the kit refuses", () => {
  let runs = 0;
  const route = (/** @type {any} */ call, /** @type {any} */ ctx) => {
    runs++;
    const [, to, fields = {}] = call.args;
    const input = ctx.programs[to.part][to.side][to.name];
    for (const k of Object.keys(fields)) if (!(k in input.fields)) ctx.error("R001", `'${k}' is not a field of ${to.part}.${to.name}`, { arg: 2, suggest: Object.keys(input.fields) });
    const why = seamProblem(input, fields);
    if (why) ctx.error("R002", why, { arg: 2 });
  };
  const { lead, kit, mix } = three({ route });
  const ds = mix.instrument(lead).instrument(kit).route("a", lead.in.note, { pitch: 60 }).route("b", kit.in.hit, { pad: "tom" }).route("c", lead.in.note, { pich: 1 }).check();
  assert.deepEqual(codes(ds), ["R002", "R001", "R002"]);
  assert.match(ds[0].message, /'pad' is "tom", not a 'kick' \| 'snare'/);
  assert.match(ds[2].message, /'pitch' is missing and has no default/);
  runs = 0;
  const bad = three({ route });
  assert.deepEqual(codes(bad.mix.instrument(bad.lead).route("a", bad.lead.in.noet, {}).route("b", bad.kit.in.hit, {}).check()), ["B003", "B003"]);
  assert.equal(runs, 0);
});

test("seamProblem judges a value against a port or a field of ctx.programs, and refuses anything else", () => {
  /** @type {any} */
  let p = null;
  const { lead, mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { p = ctx.programs.lead; } });
  mix.instrument(lead).check();
  assert.equal(seamProblem(p.in.note, { pitch: 60 }), null);
  assert.equal(seamProblem(p.in.note.fields.at, 220), null);
  assert.match(String(seamProblem(p.in.note.fields.at, [1, 2])), /point1@hz/);
  assert.match(String(seamProblem(p.in.mode, "loud")), /'soft' \| 'hard'/);
  assert.throws(() => seamProblem({ seam: "f64" }, 1), /ctx\.programs/);
});

test("a handle is still not a JavaScript value: reading, comparing or doing arithmetic on one is refused (S301)", () => {
  const { lead, mix } = three();
  assert.throws(() => lead.in.note.fields, (/** @type {any} */ e) => e.code === "S301");
  assert.throws(() => lead.in.note.record, (/** @type {any} */ e) => e.code === "S301");
  void (lead.in.gain * 2);
  void (lead.in.gain < 1);
  assert.equal(valueReadsOf(programOf(lead)).length, 2);
  assert.deepEqual(codes(errors(mix.instrument(lead).route("r", lead.in.note))), ["S301", "S301"], "it is taken as an argument, and the holder says each read");
});

test("D011: a malformed program() or handle(), each beside the form that is taken", () => {
  const d = defineDialect({ name: "holder", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "" });
  const slots = (/** @type {Record<string, any>} */ more, /** @type {Record<string, any>} */ extra = {}) => ({ root: "holder", ...extra, constructs: { holder: { opens: [name()], slots: { part: { kind: "decl", args: [program("part")] }, ...more } } } });
  /** @param {Record<string, any>} def @returns {string} */
  const refused = (def) => { try { defineGrammar(d, /** @type {any} */ (def)); } catch (e) { assert.ok(e instanceof DefinitionError); assert.ok(e.diagnostics.every((p) => p.code === "D011"), e.message); return e.message; } return ""; };
  assert.equal(refused(slots({ wire: { kind: "decl", args: [handle("out", { of: "part" }), handle(["in", "param"], { of: "part" })] }, send: { kind: "decl", args: [handle("in", { of: "part", kind: "event" })] } })), "");
  assert.match(refused(slots({ wire: { kind: "decl", args: [handle("out", { of: "prat" })] } })), /"prat".*Did you mean 'part'/);
  assert.match(refused(slots({ wire: { kind: "decl", args: [handle("out")] } })), /of/);
  assert.match(refused(slots({ wire: { kind: "decl", args: [handle("sideways", { of: "part" })] } })), /"out", "in", "frame", "param", "view"/);
  assert.match(refused(slots({ wire: { kind: "decl", args: [handle([], { of: "part" })] } })), /side/);
  assert.match(refused(slots({ wire: { kind: "decl", args: [handle("in", { of: "part", kind: "loud" })] } })), /"event" or "value"/);
  assert.match(refused(slots({ wire: { kind: "decl", args: [handle(["in", "param"], { of: "part", kind: "event" })] } })), /kind/);
  assert.match(refused(slots({ wire: { kind: "decl", args: [handle("in", { of: "part", seam: "f64" })] } })), /of, kind/);
  assert.match(refused(slots({ other: { kind: "decl", args: [program()] } })), /namespace/);
  assert.match(refused(slots({ other: { kind: "decl", args: [program("part", { dialect: 3 })] } })), /dialect/);
  assert.match(refused(slots({ other: { kind: "decl", args: [data("number"), program("part")] } })), /first/);
  assert.match(refused(slots({ other: { kind: "decl", args: [opt(program("part"))] } })), /first|opt/);
  assert.match(refused(slots({ other: { kind: "decl", args: [rest(program("part"))] } })), /first|rest/);
  assert.match(refused(slots({ other: { kind: "decl", args: [data({ p: program("part") })] } })), /ref\("part"\)/);
  assert.match(refused(slots({ other: { kind: "decl", args: [name("part")] } })), /name\(\).*program\(\)|program\(\).*name\(\)/);
  assert.match(refused({ root: "holder", constructs: { holder: { opens: [name()], slots: { part: { kind: "decl", args: [program("part")] } } }, child: { parent: "holder", opens: [program("part")] } } }), /open/);
  assert.match(refused({ root: "holder", constructs: { holder: { opens: [name()], record: "calls", slots: { part: { kind: "decl", args: [program("part")] } } } } }), /calls/);
  assert.equal(refused(slots({ pick: { kind: "decl", args: [ref("part", { use: "atMostOnce" })] }, deep: { kind: "decl", args: [data("leaf")] } }, { shapes: { leaf: { "to?": handle("view", { of: "part" }), "p?": ref("part") } } })), "");
});

test("a handle under a named shape is matched per value: two Programs' members of one name stay apart", () => {
  const d = defineDialect({ name: "holder", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "" });
  const g = defineGrammar(d, /** @type {any} */ ({ root: "holder", shapes: { end: handle("in", { of: "part" }), pair: { a: "end", b: "end", "more?": "pair" } },
    constructs: { holder: { opens: [name()], slots: { part: { kind: "decl", args: [program("part")] }, join: { kind: "decl", args: [data("pair")] } } } } }));
  const one = tone()("one"), two = tone()("two");
  const h = /** @type {any} */ (g("h")).part(one).part(two).join({ a: one.in.note, b: two.in.note, more: { a: two.in.note, b: one.in.note } });
  assert.deepEqual(h.build().join, [{ a: { part: "one", side: "in", name: "note" }, b: { part: "two", side: "in", name: "note" }, more: { a: { part: "two", side: "in", name: "note" }, b: { part: "one", side: "in", name: "note" } } }]);
  const other = /** @type {any} */ (g("h2")).part(one).join({ a: one.in.note, b: two.in.note });
  assert.deepEqual(codes(errors(other)), ["B003"], "the same value under another holder is judged by that holder");
});

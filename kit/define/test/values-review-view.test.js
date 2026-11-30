// Review probes of commit 5f2922a's ctx.programs and its strict view (kit/define/programs.js), by rev-view. Each
// asserts what the contract says (API.md ▸ "A check that reads a held Program"), or pins what the review checked and
// found sound.
import { test } from "node:test";
import assert from "node:assert/strict";
import { seamProblem, defineDialect, defineGrammar, exact, name, data } from "../index.js";
import { tone, drum, router } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);
/** The line this is called on. */
const here = () => Number(/:(\d+):\d+\)?$/.exec(String(new Error().stack).split("\n")[2])?.[1]);
/** A lead and a kit, built, and a router that holds neither yet. @returns {{ lead: any, kit: any, mix: any }} */
const three = (checks = {}) => ({ lead: tone()("lead").voice("a", { ratio: 1 }).param("cutoff", { value: 2 }), kit: drum()("kit").pad("kick", { tune: 1 }), mix: router(checks)("mix") });

test("an async check is refused (D038), and what it reads or says after an await reaches no later check()", async () => {
  /** @type {any} */
  let pending = null;
  const { lead, mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) {
    pending = (async () => { await null; ctx.error("E001", "late"); void ctx.programs.bass; })();
    return pending;
  } });
  mix.instrument(lead);
  const first = mix.check();
  const outcome = await pending.then(() => "resolved", (/** @type {any} */ e) => `rejected: ${e?.constructor?.name}`);
  const second = mix.check();
  assert.deepEqual({ first: codes(first), outcome, second: codes(second) }, { first: ["D038"], outcome: "rejected: StrictRead", second: ["D038"] });
  assert.match(first[0].message, /a check is synchronous/);
});

test("D037 lands at the line of the read, in a root check, a slot check run at its call, and a slot check that waited", () => {
  /** @type {Record<string, number>} */
  const at = {};
  const { lead, kit, mix } = three({
    check(/** @type {any} */ _r, /** @type {any} */ ctx) {
      at.root = here() + 1;
      void ctx.programs.lead.in.nope;
    },
    tap(/** @type {any} */ c, /** @type {any} */ ctx) {
      at[c.args[0].part] = here() + 1;
      void ctx.programs[c.args[0].part].out.nope;
    },
  });
  const ds = mix.instrument(lead).tap(lead.out.done).tap(kit.out.beat).instrument(kit).check();
  assert.deepEqual(codes(ds), ["D037", "D037", "D037"]);
  assert.deepEqual(ds.map((/** @type {any} */ d) => /** @type {any} */ (d).loc.start.line), [at.lead, at.kit, at.root], "the call-time tap, the waiting tap, the root");
  assert.ok(ds.every((/** @type {any} */ d) => /** @type {any} */ (d).file === import.meta.url));
});

test("a held Program's D037 is reported once, in its own diagnostics and its holder's, and the holder is not built", () => {
  const inner = router({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { void ctx.programs.lead.nope; } });
  const outer = router();
  const { lead } = three();
  const sub = inner("sub").instrument(lead);
  const top = outer("top").instrument(sub);
  assert.deepEqual(codes(sub.check()), ["D037"]);
  const ds = top.check();
  assert.deepEqual(codes(ds), ["D037"], "once, from the held Program");
  assert.match(ds[0].message, /ctx\.programs\.lead has no 'nope'/);
  assert.throws(() => top.build(), /D037/);
  assert.deepEqual(codes(sub.check()), ["D037"], "the holder's check left the held Program's diagnostics as they were");
});

test("a check's view is its own: what one check's view caches is not what the next check reads", () => {
  /** @type {any[]} */
  const views = [];
  const { lead, mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { views.push(ctx.programs, ctx.programs); } });
  mix.instrument(lead).check();
  mix.check();
  assert.equal(views[0], views[1], "one view per check");
  assert.notEqual(views[0], views[2], "a fresh view per run");
  assert.notEqual(views[0].lead.param, views[2].lead.param);
  assert.throws(() => { views[0].lead.param.cutoff.value = 9; }, TypeError);
  assert.equal(views[2].lead.param.cutoff.value, 2);
});

test("an array in ctx.programs is strict too: an index or a name it lacks is refused, not undefined", () => {
  /** @type {Record<string, unknown>} */
  const got = {};
  const { kit, mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) {
    const options = ctx.programs.kit.in.hit.fields.pad.options;
    got.length = options.length;
    got.all = [[...options], options.map((/** @type {string} */ o) => o), options.includes("snare"), options.join(), JSON.stringify(options), Array.isArray(options)];
    try { got.index = options[9]; } catch (e) { got.index = /** @type {Error} */ (e).message.slice(0, 4); }
  } });
  const ds = mix.instrument(kit).check();
  assert.equal(got.length, 2, "a legitimate read still works");
  assert.deepEqual(got.all, [["kick", "snare"], ["kick", "snare"], true, "kick,snare", '["kick","snare"]', true]);
  assert.deepEqual({ index: got.index, codes: codes(ds) }, { index: "D037", codes: ["D037"] });
});

test("reading a whole port as text gives its seam or is refused with D037, not a bare TypeError out of the builder", () => {
  const { lead, mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { void `${ctx.programs.lead.in.note}`; } });
  mix.instrument(lead);
  assert.doesNotThrow(() => mix.check());
});

test("every declared name reads: views with and without a frame, a frame, a field's default and options, a Dialect without frames", () => {
  /** @type {any} */
  let p = null;
  const { lead, kit, mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) {
    const { lead: l, kit: k } = ctx.programs;
    p = { dims: l.frame.hz.dims, def: l.in.note.fields.velocity.default, opts: [...k.in.hit.fields.pad.options], view: Object.keys(l.view), frames: Object.keys(k.frame), note: k.out.beat.note, kind: l.out.level.kind, mode: l.in.mode.seam };
  } });
  assert.deepEqual(mix.instrument(lead).instrument(kit).check(), []);
  assert.deepEqual(p, { dims: 1, def: 1, opts: ["kick", "snare"], view: [], frames: [], note: "a pad that sounded", kind: "value", mode: "'soft' | 'hard'" });
});

test("a slot check's call.args and ctx.program carry a held Program's name, never its builder chain or record", () => {
  /** @type {any[]} */
  const seen = [];
  const { lead, mix } = three({ tap(/** @type {any} */ c, /** @type {any} */ ctx) { seen.push(c.args, ctx.program); } });
  mix.instrument(lead).tap(lead.out.done).check();
  const [, program] = seen;
  assert.equal(JSON.stringify(program).includes("voice"), false, "the holder's record has none of the held Program's calls");
  assert.equal(seamProblem.length, 2);
});

test("an array inside a param's declaration is strict and takes no write, at any depth", () => {
  /** @type {any[]} */
  const got = [];
  const { mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) {
    const options = ctx.programs.lead.param.kind.options;
    got.push(options[1], Reflect.set(options, 0, "z"), Object.getOwnPropertyDescriptor(options, "0")?.value);
    void options.nope;
  } });
  // the tone language again, with a param that declares its options
  const { dialect, grammar } = tone();
  const slots = /** @type {any} */ ({ ...grammar.constructs.tone.slots, param: { kind: "decl", args: [name("param"), data({ value: "string", options: "string[]" })], as: "params" } });
  const lead = /** @type {any} */ (defineGrammar(dialect, { ...grammar, constructs: { tone: { ...grammar.constructs.tone, slots } } }))("lead").voice("a", { ratio: 1 }).param("kind", { value: "a", options: ["a", "b"] });
  assert.deepEqual(codes(mix.instrument(lead).check()), ["D037"]);
  assert.deepEqual(got, ["b", false, "a"]);
});

test("a frame's dims are its Dialect's", () => {
  const flat = /** @type {any} */ (defineGrammar(defineDialect({
    name: "flat", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
    slots: {}, state: { t: "f64" }, text: () => "", frames: { px: { dims: 2, note: "pixels" } },
  }), { root: "flat", constructs: { flat: { opens: [name()], slots: {} } } }));
  /** @type {unknown} */
  let dims;
  const { mix } = three({ check(/** @type {any} */ _r, /** @type {any} */ ctx) { dims = ctx.programs.page.frame.px.dims; } });
  assert.deepEqual(mix.instrument(flat("page")).check(), []);
  assert.equal(dims, 2);
});

// What kit/define says of a whole Program file that holds Programs: a handle read as a value (S301), the scan for a
// handle tested as a condition, siteOf's count of calls across the file's Programs, and a read of `$` in a language
// with no params. The languages are fixtures/holders.js's router, layout and instruments.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, siteOf, scanHandleTests } from "../index.js";
import { tone, router, face, layout } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);
/** The line this is called on. */
const here = () => Number(/:(\d+):\d+\)?$/.exec(String(new Error().stack).split("\n")[2])?.[1]);

// ---- a handle read as a value ----

test("S301 at .check() for a held Program's handle read as a value, at the read's line, for a holder of any language", () => {
  const body = face()("body").weight(400);
  let line = 0;
  const doc = /** @type {any} */ (layout()("doc")).face(body, { size: 12 }); line = here() + 1;
  const wide = body.frame.em * 2;
  assert.ok(Number.isNaN(wide));
  const ds = doc.check();
  assert.deepEqual(codes(ds), ["S301"]);
  assert.equal(ds[0].loc.start.line, line);
  assert.match(ds[0].file, /holder-file-additions\.test\.js$/);
  assert.match(ds[0].message, /body\.frame\.em/);
  assert.match(ds[0].tip, /handle/);
  assert.throws(() => doc.build(), /S301/);
});

test("S301 once for a Program two holders hold, and for the holder's own param read as a value", () => {
  const lead = tone()("lead");
  const inner = /** @type {any} */ (router()("inner")).instrument(lead);
  const mix = /** @type {any} */ (router()("mix")).instrument(inner).instrument(lead).param("n", { value: 1 });
  void `${lead.out.level}`;
  assert.deepEqual(codes(mix.check()), ["S301"]);
  void (mix.param.n > 0);
  assert.deepEqual(mix.check().map((/** @type {any} */ d) => d.message.split(" ")[0]), ["lead.out.level", "mix.param.n"]);
  assert.throws(() => mix.build(), /S301/);
});

test("S301 through run, for a held Program's handle and the returned Program's own", () => {
  const held = run(() => { const lead = /** @type {any} */ (tone()("lead")); const x = lead.in.gain + 1; return /** @type {any} */ (router()("mix")).instrument(lead).tempo(Number.isNaN(x) ? 1 : 2); });
  assert.equal(held.record, null);
  assert.deepEqual(codes(held.diagnostics), ["S301"]);
  const own = run(() => { const mix = /** @type {any} */ (router()("mix")).instrument(tone()("lead")).param("n", { value: 1 }); void (mix.param.n * 2); return mix; });
  assert.deepEqual(codes(own.diagnostics), ["S301"]);
});

test("no S301 where no handle is read, a B004 about a handle among them; a file with one Program is as before", () => {
  const lead = tone()("lead");
  const refused = /** @type {any} */ (router()("mix")).instrument(lead).tap(lead.in.note).level(lead.out.level, 1);
  assert.deepEqual(codes(refused.check()), ["B004", "B004"]);
  const one = run(() => { const a = /** @type {any} */ (tone()("a")); void (a.in.gain * 2); return a.voice("v", { ratio: 1 }); });
  assert.deepEqual(one.diagnostics, []);
});

// ---- the scan for a handle tested as a condition ----

test("scanHandleTests reports every handle tested or compared in a Program file's text, at its line", () => {
  const text = [
    "export default () => {",
    "  if (lead.out.done) {}",
    "  const x = !kit.in.hit;",
    "  const y = body.frame.em ?? 1;",
    "  const z = mix.param.n === undefined;",
    "  for (; doc.view.page;) {}",
    "};",
  ].join("\n");
  const ds = scanHandleTests(text, "doc.js");
  assert.deepEqual(ds.map((d) => [d.code, d.severity, d.file, d.loc.start.line]), [2, 3, 4, 5, 6].map((n) => ["S301", "error", "doc.js", n]));
  assert.match(ds[0].message, /lead\.out\.done/);
  assert.ok(ds[0].tip);
});

test("scanHandleTests takes a handle passed on, and refuses text that does not parse", () => {
  assert.deepEqual(scanHandleTests("export default () => mix('m').instrument(lead).tap(lead.out.done).plan({ steps: [{ to: lead.in.gain }] });", "m.js"), []);
  assert.throws(() => scanHandleTests("export default (", "m.js"));
});

// ---- siteOf's count across a file ----

test("siteOf counts a call's place across every Program of the file", () => {
  const t = tone();
  const voiced = (/** @type {string} */ n) => /** @type {any} */ (t(n)).voice("v", { ratio: 1 });
  const built = /** @type {any} */ (run(() => /** @type {any} */ (router()("mix")).instrument(voiced("a")).instrument(voiced("b")).tempo(1)));
  assert.equal(siteOf(built.programs.a.record, "arg.a.voice#0:1.ratio")?.calls, 2);
  assert.equal(siteOf(built.programs.b.record, "arg.b.voice#0:1.ratio")?.calls, 2);
  assert.equal(siteOf(built.record, "arg.mix.tempo:0")?.calls, 1);
  const alone = /** @type {any} */ (run(() => voiced("a")));
  assert.equal(siteOf(alone.record, "arg.a.voice#0:1.ratio")?.calls, 1);
});

// ---- $ in a language with no params ----

test("B003 for a read of $ says the language has no params when a Program open at the read has no param slot", () => {
  const l = layout();
  const after = run(($) => { const doc = /** @type {any} */ (l("doc")); void $.n; return doc; });
  // a held part is the one open at the read, so it is the one named; the tip allows for a returned Program yet to open
  const holding = run(($) => { const body = face()("body").weight(400); const size = $.n; return /** @type {any} */ (l("doc")).face(body, { size }); });
  const part = run(($) => { const body = face()("body").weight(400); void $.n; return /** @type {any} */ (router()("mix")).instrument(body); });
  for (const [built, language] of [[after, "layout"], [holding, "face"], [part, "face"]]) {
    const b = /** @type {any} */ (built);
    assert.deepEqual(codes(b.diagnostics), ["B003"]);
    assert.match(b.diagnostics[0].message, new RegExp(`'n'.*${language} language has no params`));
    assert.doesNotMatch(b.diagnostics[0].tip, /\.param\(/);
    assert.match(b.diagnostics[0].tip, /literal.*if the file returns another Program/);
    assert.equal(b.record, null);
  }
});

test("a read of $ before any Program opens keeps the ordinary B003, whose tip says a literal does where there are no params", () => {
  const l = layout();
  const before = run(($) => /** @type {any} */ (l($.n > 1 ? "a" : "b")));
  const caught = run(($) => { try { void $.n; } catch { /* goes on */ } return /** @type {any} */ (l("doc")); });
  const looped = run(($) => { let i = 0; while (!(i >= $.n)) i++; return /** @type {any} */ (l("doc")); });
  for (const built of [before, caught, looped]) {
    assert.deepEqual(codes(built.diagnostics), ["B003"]);
    assert.match(built.diagnostics[0].message, /before the Program declares it/);
    assert.match(built.diagnostics[0].tip, /a language with no params takes the value as a literal/);
    assert.equal(built.record, null);
  }
});

test("B003 for a read of $ is unchanged where the Grammar has a param slot", () => {
  const t = tone();
  const early = run(($) => /** @type {any} */ (t($.n > 1 ? "a" : "b")));
  assert.match(early.diagnostics[0].message, /before the Program declares it/);
  const late = run(($) => { const a = /** @type {any} */ (t("a")); void $.n; return a; });
  assert.match(late.diagnostics[0].message, /there is no param 'n' declared before this read/);
  const nothing = run(($) => /** @type {any} */ ($.n));
  assert.match(nothing.diagnostics[0].message, /before the Program declares it/);
});

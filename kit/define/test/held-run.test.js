// A file with several Programs in `run` (the returned one is the file's, every other is handed to a program()
// argument), `$` in such a file, an override into a held Program, and a package's views known to its builder
// through defineUI. The languages are fixtures/holders.js's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, defineUI, BUILD_CODES, isHandle } from "../index.js";
import { tone, drum, router, face, layout } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);
/** The line this is called on. */
const here = () => Number(/:(\d+):\d+\)?$/.exec(String(new Error().stack).split("\n")[2])?.[1]);

test("a file that opens three Programs and returns one builds, and run returns the held Programs beside the record", () => {
  const t = tone(), d = drum(), r = router();
  const built = /** @type {any} */ (run(() => {
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
    const kit = /** @type {any} */ (d("kit")).pad("kick", { tune: 1 });
    return /** @type {any} */ (r("mix")).instrument(lead).instrument(kit).route("r", lead.in.note, { pitch: 60 }).tempo(120);
  }));
  assert.deepEqual(built.diagnostics, []);
  assert.equal(built.record.name, "mix");
  assert.deepEqual(built.record.instrument, { lead: { dialect: "tone" }, kit: { dialect: "drum" } });
  assert.deepEqual(Object.keys(built.programs), ["lead", "kit"]);
  assert.equal(built.programs.lead.dialect, "tone");
  assert.deepEqual(built.programs.lead.record.voice, { a: { ratio: 2 } });
  assert.deepEqual(built.programs.kit.record.pad, { kick: { tune: 1 } });
  assert.deepEqual(t.lower(built.programs.lead.record).diagnostics, [], "a held record is its own Program's, whole");
  const alone = /** @type {any} */ (run(() => /** @type {any} */ (t("solo")).voice("a", { ratio: 1 })));
  assert.deepEqual(alone.programs, {}, "a file with one Program holds none");
});

test("B020: a Program opened and never handed over is refused, naming it and the slots that take a Program", () => {
  assert.match(BUILD_CODES.B020, /never handed/);
  const t = tone(), r = router();
  let at = 0;
  const built = run(() => {
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
    at = here(); /** @type {any} */ (t("spare")).voice("a", { ratio: 2 });
    return /** @type {any} */ (r("mix")).instrument(lead);
  });
  assert.equal(built.record, null);
  assert.deepEqual(codes(built.diagnostics), ["B020"]);
  assert.match(built.diagnostics[0].message, /tone 'spare'/);
  assert.match(built.diagnostics[0].tip, /\.instrument\(<part>\).*\.lead\(<part>/);
  assert.equal(built.diagnostics[0].loc.start.line, at);
  const inner = run(() => {
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
    /** @type {any} */ (r("unused")).instrument(lead);
    return /** @type {any} */ (r("mix")).tempo(1);
  });
  assert.deepEqual(codes(inner.diagnostics), ["B020"], "handed to a Program that is itself never handed over: one refusal, of the holder");
  assert.match(inner.diagnostics[0].message, /router 'unused'/);
});

test("B016 keeps its meaning: a second Program where no Grammar of the file takes one, at the second opening", () => {
  const t = tone();
  let at = 0;
  const built = run(() => { const a = /** @type {any} */ (t("first")).voice("a", { ratio: 1 }); at = here(); t("spare"); return a; });
  assert.equal(built.record, null);
  assert.deepEqual(codes(built.diagnostics), ["B016"]);
  assert.equal(built.diagnostics[0].message, "the Program's code opens a second Program, tone 'spare', after tone 'first': a Program file builds one Program, so it opens its root once");
  assert.equal(built.diagnostics[0].loc.start.line, at);
});

test("$ is the returned Program's params: a held Program's param read at build time is refused (B021)", () => {
  assert.match(BUILD_CODES.B021, /held Program/);
  const t = tone(), r = router();
  for (const rootFirst of [true, false]) {
    const bad = run(($) => {
      let lead = /** @type {any} */ (null), mix = /** @type {any} */ (null);
      const openLead = () => { lead = /** @type {any} */ (t("lead")).param("cutoff", { value: 7 }).voice("a", { ratio: 1 }); };
      const openMix = () => { mix = /** @type {any} */ (r("mix")); };
      if (rootFirst) { openMix(); openLead(); } else { openLead(); openMix(); }
      return mix.instrument(lead).tempo(/** @type {any} */ ($).cutoff);
    });
    assert.equal(bad.record, null);
    assert.deepEqual(codes(bad.diagnostics), ["B021"], String(rootFirst));
    assert.match(bad.diagnostics[0].message, /\$\.cutoff.*tone 'lead'.*router 'mix'/);
    assert.match(bad.diagnostics[0].file, /held-run\.test\.js$/);
  }
});

test("$ answers the returned Program when a held Program declares a param of the same name, whichever was opened first", () => {
  const t = tone(), r = router();
  for (const rootFirst of [true, false]) {
    const file = (/** @type {any} */ $) => {
      let lead = /** @type {any} */ (null), mix = /** @type {any} */ (null);
      const openLead = () => { lead = /** @type {any} */ (t("lead")).param("cutoff", { value: 7 }).voice("a", { ratio: 1 }); };
      const openMix = () => { mix = /** @type {any} */ (r("mix")).param("cutoff", { value: 3 }); };
      if (rootFirst) { openMix(); openLead(); } else { openLead(); openMix(); }
      return mix.instrument(lead).tempo($.cutoff);
    };
    const built = /** @type {any} */ (run(file));
    assert.deepEqual(built.diagnostics, [], String(rootFirst));
    assert.equal(built.record.tempo, 3);
    assert.deepEqual(built.record.reads.map((/** @type {any} */ x) => [x.param, x.value, x.by]), [["cutoff", 3, "mix.tempo"]]);
    assert.equal(/** @type {any} */ (run(file, { values: { cutoff: 5 } })).record.tempo, 5);
    assert.deepEqual(built.programs.lead.record.params, { cutoff: { value: 7 } }, "a host value sets the returned Program's param only");
  }
  const single = /** @type {any} */ (run(($) => /** @type {any} */ (t("solo")).param("cutoff", { value: 3 }).voice("a", { ratio: /** @type {any} */ ($).cutoff }), { values: { cutoff: 5 } }));
  assert.deepEqual(single.record.voice, { a: { ratio: 5 } });
  assert.deepEqual(single.record.reads.map((/** @type {any} */ x) => x.by), ["solo.voice#0"]);
});

test("a Program handed to two holders of one file is built once, and its diagnostic is reported once at its own line", () => {
  let checks = 0;
  const t = tone(), r = router(), counted = router({ check() { checks++; } });
  const file = (/** @type {number} */ ratio) => () => {
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio });
    const inner = /** @type {any} */ (counted("inner")).instrument(lead);
    return /** @type {any} */ (r("mix")).instrument(inner).instrument(lead);
  };
  const built = /** @type {any} */ (run(file(1)));
  assert.deepEqual(built.diagnostics, []);
  assert.equal(checks, 1, "the inner Program's check ran once in the build");
  assert.deepEqual(Object.keys(built.programs), ["inner", "lead"]);
  const bad = run(file(-1));
  assert.equal(bad.record, null);
  assert.deepEqual(codes(bad.diagnostics), ["B004"]);
  assert.match(bad.diagnostics[0].message, /tone 'lead'/);
});

test("B002: two Programs of one file with one name, since run's result names a held Program by its name", () => {
  const t = tone(), r = router();
  const built = run(() => {
    const inner = /** @type {any} */ (r("inner")).instrument(/** @type {any} */ (t("lead")).voice("a", { ratio: 1 }));
    return /** @type {any} */ (r("mix")).instrument(inner).instrument(/** @type {any} */ (t("lead")).voice("a", { ratio: 2 }));
  });
  assert.deepEqual(codes(built.diagnostics), ["B002"]);
  assert.match(built.diagnostics[0].message, /'lead'/);
});

test("an override reaches an argument of a held Program: its address is the call's, with the Program's name and a slash before it when two Programs have such a call", () => {
  const t = tone(), r = router();
  const file = () => {
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
    return /** @type {any} */ (r("mix")).instrument(lead).tempo(120);
  };
  const plain = /** @type {any} */ (run(file, { args: { "lead.voice#0:1.ratio": 5, "mix.tempo:0": 90 } }));
  assert.deepEqual(plain.diagnostics, []);
  assert.deepEqual(plain.programs.lead.record.voice, { a: { ratio: 5 } });
  assert.equal(plain.record.tempo, 90);
  const prefixed = /** @type {any} */ (run(file, { args: { "lead/lead.voice#0:1.ratio": 6 } }));
  assert.deepEqual(prefixed.programs.lead.record.voice, { a: { ratio: 6 } });
  const refused = /** @type {any} */ (run(file, { args: { "lead.voice#0:1.ratio": -1 } }));
  assert.deepEqual(codes(refused.diagnostics), ["B004"], "the held Program is built as if its text held the value");
  assert.throws(() => run(file, { args: { "lead.voice#3:1.ratio": 5 } }), /no call/);
  assert.throws(() => run(file, { args: { "kit/lead.voice#0:1.ratio": 5 } }), /no call/);
  const two = () => {
    const a = /** @type {any} */ (r("a")).tempo(1), b = /** @type {any} */ (r("b")).tempo(2);
    /** @type {any} */ (b).instrument(/** @type {any} */ (t("lead")).voice("x", { ratio: 1 }));
    return /** @type {any} */ (r("mix")).instrument(a).instrument(b).instrument(/** @type {any} */ (t("solo")).voice("x", { ratio: 1 }));
  };
  assert.equal(/** @type {any} */ (run(two, { args: { "b.tempo:0": 9 } })).programs.b.record.tempo, 9);
  const d = drum();
  const twins = () => {
    const k1 = /** @type {any} */ (d("k1")).pad("kick", { tune: 1 }), k2 = /** @type {any} */ (d("k2")).pad("kick", { tune: 1 });
    k1.fill("roll").hits(2);
    k2.fill("roll").hits(3);
    return /** @type {any} */ (r("mix")).instrument(k1).instrument(k2);
  };
  assert.throws(() => run(twins, { args: { "roll.hits:0": 7 } }), /'roll\.hits:0' is a call of 2 Programs of the file \(k1, k2\).*'k1\/roll\.hits:0'/);
  const one = /** @type {any} */ (run(twins, { args: { "k2/roll.hits:0": 7 } }));
  assert.deepEqual([one.programs.k1.record.fill[0].hits, one.programs.k2.record.fill[0].hits], [2, 7]);
});

test("an error the file's own code throws still escapes run, and carries the place of its first frame in the file", () => {
  const t = tone();
  let at = 0;
  try {
    run(() => { t("lead"); at = here(); return /** @type {any} */ (globalThis).noSuchPart.out; });
    assert.fail("run should throw");
  } catch (e) {
    assert.ok(e instanceof TypeError);
    const site = /** @type {any} */ (e).site;
    assert.match(site.file, /held-run\.test\.js$/);
    assert.equal(site.loc.start.line, at);
  }
});

test("defineUI tells the builder's Grammar its views: a view handle is known, carries label and frame, and handle(\"view\") checks it", () => {
  const t = tone();
  const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 1 });
  assert.equal(lead.view.keys.known, false, "no UI is defined yet");
  const holder = (/** @type {any} */ view, /** @type {any} */ check) => {
    const l = layout({ view: check });
    return /** @type {any} */ (l("doc")).shows(lead).place(view);
  };
  const none = holder(lead.view.keys, undefined).check();
  assert.deepEqual(codes(none), ["B003"]);
  assert.match(none[0].message, /no UI/);
  assert.match(none[0].tip, /defineUI\(/);
  defineUI(t, { views: { keys: { element: "tone-keys", module: "./tone-keys.js", label: "Keys", frame: "hz" }, scope: { element: "tone-scope", module: "./tone-scope.js" } } });
  const h = lead.view.keys;
  assert.ok(isHandle(h));
  assert.equal(h.known, true);
  assert.equal(h.label, "Keys");
  assert.equal(h.frame, "hz");
  assert.equal(lead.view.scope.frame, null);
  assert.equal(lead.view.kyes.known, false);
  /** @type {any} */
  let seen = null;
  assert.deepEqual(holder(lead.view.keys, (/** @type {any} */ call, /** @type {any} */ ctx) => { seen = ctx.programs[call.args[0].part].view; }).check(), []);
  assert.deepEqual(JSON.parse(JSON.stringify(seen)), { keys: { label: "Keys", frame: "hz" }, scope: { label: "scope", frame: null } });
  const typo = holder(lead.view.kyes, undefined).check();
  assert.deepEqual(codes(typo), ["B003"]);
  assert.match(typo[0].message, /no view 'kyes'.*Did you mean 'keys'/);
  assert.match(typo[0].tip, /keys, scope/);
  defineUI(t, { views: { scope: { element: "tone-scope", module: "./tone-scope.js" } } });
  assert.equal(lead.view.keys.known, false, "the latest defineUI on a builder is the one its handles know");
  void face;
});

// Review probes of commit 5f2922a, the run surface (a file of several Programs, overrides and Argument addresses,
// views known through defineUI), and the tests of the fixes. Each asserts what the contract says. The languages are fixtures/holders.js's, plus a run-time-params language and a chart language here.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, defineDialect, defineGrammar, defineUI, exact, name, data, program } from "../index.js";
import { siteOf } from "../sites.js";
import { tone, drum, router } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);
/** The line this is called on. */
const here = () => Number(/:(\d+):\d+\)?$/.exec(String(new Error().stack).split("\n")[2])?.[1]);

/** A sensor language whose Dialect knows `clock` only at run time, with a param slot. */
const sensor = () => defineGrammar(defineDialect({
  name: "sensor", numberType: "f64", text: () => "",
  objects: { P: { label: "the params", members: { clock: "f64" } } },
  globals: { $: "P" },
  params: { object: "P", name: "$", runtime: ["clock"] },
  spaces: { row: { pure: true } },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {}, state: { t: "f64" },
}), {
  root: "sensor",
  params: { slot: "param" },
  constructs: { sensor: { opens: [name()], slots: {
    param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
    rate: { kind: "decl", args: [data("number")], once: true },
  } } },
});

/** A chart language (not a game): it holds data sources, with a param slot whose declarations take no bounds. */
const chart = () => defineGrammar(defineDialect({
  name: "chart", numberType: "f64", text: () => "",
  spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, state: { t: "f64" },
}), {
  root: "chart",
  params: { slot: "param" },
  constructs: { chart: { opens: [name()], slots: {
    param: { kind: "decl", args: [name("param"), data({ value: "number" })], as: "params" },
    series: { kind: "decl", args: [program("source")] },
    width: { kind: "decl", args: [data("number")], once: true },
  } } },
});

test("first build of a file of several: a host value is judged against the returned Program's declaration, not a held one's", () => {
  const t = tone(), r = router();
  const file = (/** @type {any} */ $) => {
    const mix = /** @type {any} */ (r("mix")).param("cutoff", { value: 3 });
    const lead = /** @type {any} */ (t("lead")).param("cutoff", { value: 7, max: 10 }).voice("a", { ratio: 1 });
    return mix.instrument(lead).tempo($.cutoff);
  };
  const built = /** @type {any} */ (run(file, { values: { cutoff: 50 } }));
  assert.deepEqual(built.diagnostics, []);
  assert.equal(built.record.tempo, 50, "mix declares cutoff with no bound: 50 is its value");
});

test("first build of a file of several: a host value's type is judged against the returned Program's declaration", () => {
  const s = sensor(), c = chart();
  const file = (/** @type {any} */ $) => {
    const board = /** @type {any} */ (c("board")).param("n", { value: 4 });
    const probe = /** @type {any} */ (s("probe")).param("n", { value: 1, min: 0, max: 2 }).rate(1);
    return board.series(probe).width($.n);
  };
  const built = /** @type {any} */ (run(file, { values: { n: 9 } }));
  assert.equal(built.record?.width, 9, `got ${built.diagnostics?.map((/** @type {any} */ d) => d.code)}`);
});

test("an early read of a name only a held Program's Dialect knows at run time is B003 for the returned Program, not B014", () => {
  const s = sensor(), r = router();
  const built = run(($) => {
    const clock = /** @type {any} */ ($).clock;
    const probe = /** @type {any} */ (s("probe")).rate(1);
    return /** @type {any} */ (r("mix")).instrument(probe).tempo(clock ?? 1);
  });
  assert.equal(built.record, null);
  assert.deepEqual(codes(built.diagnostics), ["B003"], built.diagnostics[0]?.message);
});

test("a read after every opening, of a name no Program declares, is judged by the returned Program's Dialect (B014 or B003)", () => {
  const s = sensor(), c = chart();
  const heldFirst = run(($) => {
    const probe = /** @type {any} */ (s("probe")).rate(1);
    const board = /** @type {any} */ (c("board")).series(probe);
    return board.width(/** @type {any} */ ($).clock);
  });
  assert.deepEqual(codes(heldFirst.diagnostics), ["B003"], `chart knows no clock: ${heldFirst.diagnostics[0]?.message}`);
  assert.doesNotMatch(heldFirst.diagnostics[0]?.message ?? "", /known only while/);
});

test("a Program handed to two holders: a holder's diagnostic about it is at that holder's call, once each", () => {
  const t = tone(), r = router();
  let atInner = 0, atMix = 0;
  const built = run(() => {
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 1 });
    atInner = here(); const inner = /** @type {any} */ (r("inner")).instrument(lead).level(lead.in.nope, 1);
    atMix = here(); return /** @type {any} */ (r("mix")).instrument(inner).instrument(lead).level(lead.in.nope, 2);
  });
  assert.equal(built.record, null);
  const lines = built.diagnostics.map((d) => [d.code, d.loc.start.line]);
  assert.equal(lines.length, 2, JSON.stringify(built.diagnostics.map((d) => [d.code, d.loc.start.line, d.message])));
  assert.deepEqual(lines.map((x) => x[1]).sort(), [atInner, atMix].sort());
});

test("a held Program's own diagnostic, with two holders, is once at its own line", () => {
  const d = drum(), r = router();
  let at = 0;
  const built = run(() => {
    at = here(); const kit = /** @type {any} */ (d("kit"));
    const inner = /** @type {any} */ (r("inner")).instrument(kit);
    return /** @type {any} */ (r("mix")).instrument(inner).instrument(kit);
  });
  assert.equal(built.record, null);
  assert.deepEqual(built.diagnostics.map((x) => [x.code, x.loc.start.line]), [["B005", at]]);
});

test("an override into a held Program leaves siteOf of its record saying what the text holds", () => {
  const t = tone(), r = router();
  const file = () => {
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
    return /** @type {any} */ (r("mix")).instrument(lead).tempo(120);
  };
  for (const address of ["lead.voice#0:1.ratio", "lead/lead.voice#0:1.ratio"]) {
    const built = /** @type {any} */ (run(file, { args: { [address]: 5 } }));
    const site = siteOf(built.programs.lead.record, "arg.lead.voice#0:1.ratio");
    assert.equal(site?.value, 5, address);
    assert.equal(site?.source, 2, `${address}: the text still holds 2`);
    assert.equal(siteOf(built.record, "arg.lead.voice#0:1.ratio"), null, "the returned record has no such call");
  }
});

test("an override naming the returned Program with a slash lands on it, and a held Program's name never reaches the holder's call", () => {
  const d = drum(), r = router();
  const file = () => {
    const k1 = /** @type {any} */ (d("k1")).pad("kick", { tune: 1 });
    k1.fill("roll").hits(2);
    return /** @type {any} */ (r("mix")).instrument(k1).tempo(1);
  };
  assert.equal(/** @type {any} */ (run(file, { args: { "mix/mix.tempo:0": 4 } })).record.tempo, 4);
  assert.throws(() => run(file, { args: { "k1/mix.tempo:0": 4 } }), /no call/);
  assert.throws(() => run(file, { args: { "mix/roll.hits:0": 4 } }), /no call/);
  assert.equal(/** @type {any} */ (run(file, { args: { "k1/roll.hits:0": 4 } })).programs.k1.record.fill[0].hits, 4);
});

test("a prefixed override in a file of several that reads $ (so built twice): placed on the named Program only", () => {
  const d = drum(), r = router();
  const file = (/** @type {any} */ $) => {
    const k1 = /** @type {any} */ (d("k1")).pad("kick", { tune: 1 });
    k1.fill("roll").hits(2);
    const k2 = /** @type {any} */ (d("k2")).pad("kick", { tune: 1 });
    k2.fill("roll").hits(3);
    return /** @type {any} */ (r("mix")).param("n", { value: 1 }).instrument(k1).instrument(k2).tempo($.n);
  };
  const built = /** @type {any} */ (run(file, { args: { "k2/roll.hits:0": 7 }, values: { n: 2 } }));
  assert.deepEqual([built.programs.k1.record.fill[0].hits, built.programs.k2.record.fill[0].hits, built.record.tempo], [2, 7, 2]);
});

test("run is a pure function of the file and its values: the same file twice gives the same result", () => {
  const t = tone(), r = router();
  const file = (/** @type {any} */ $) => {
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
    return /** @type {any} */ (r("mix")).param("n", { value: 1 }).instrument(lead).tempo($.n);
  };
  const a = /** @type {any} */ (run(file, { args: { "lead.voice#0:1.ratio": 5 }, values: { n: 3 } }));
  const b = /** @type {any} */ (run(file));
  const c = /** @type {any} */ (run(file, { args: { "lead.voice#0:1.ratio": 5 }, values: { n: 3 } }));
  assert.deepEqual(JSON.parse(JSON.stringify(a)), JSON.parse(JSON.stringify(c)));
  assert.deepEqual(b.programs.lead.record.voice, { a: { ratio: 2 } });
  assert.equal(b.record.tempo, 1);
});

test("a file of several that reads $ runs its code a second time, once it knows which Program is returned", () => {
  const t = tone(), r = router();
  let runs = 0;
  run(($) => {
    runs++;
    const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
    return /** @type {any} */ (r("mix")).param("n", { value: 1 }).instrument(lead).tempo(/** @type {any} */ ($).n);
  });
  assert.equal(runs, 2);
});

test("B016 with a host value the Program lacks: still the host's TypeError, as before the commit", () => {
  const t = tone();
  assert.throws(() => run(() => { const a = /** @type {any} */ (t("first")).voice("a", { ratio: 1 }); t("spare"); return a; }, { values: { nope: 1 } }), /declares no param 'nope'/);
});

test("B016 after an earlier refusal: the refusals in the order the code met them, as before the commit", () => {
  const t = tone();
  const built = run(($) => {
    const a = /** @type {any} */ (t("first")).voice("a", { ratio: 1 });
    try { void (/** @type {any} */ ($).nope); } catch { /* caught, still refused */ }
    t("spare");
    return a;
  });
  assert.deepEqual(codes(built.diagnostics), ["B003", "B016"]);
});

test("defineUI: a known view handle named like an input port carries no port's seam into a workbench diagnostic", async () => {
  const { workbench } = await import("../../workbench/index.js");
  const t = tone();
  const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 1 });
  const other = /** @type {any} */ (t("other")).voice("a", { ratio: 1 });
  defineUI(t, { views: { gain: { element: "tone-gain", module: "./tone-gain.js" } } });
  const c = /** @type {any} */ (workbench("views-probe")).part(lead).part(other).wire(lead.view.gain, other.in.gain).show("state");
  const ds = c.check().filter((/** @type {any} */ d) => d.code === "B004");
  assert.equal(ds.length, 1, JSON.stringify(ds));
  assert.match(ds[0].message, /lead\.view\.gain is a view handle/);
  assert.equal(ds[0].from?.seam, undefined, `a view has no seam; got the in port's: ${ds[0].from?.seam}`);
});

test("a chain three deep (chart holds chart holds sensor): an override and a diagnostic land on the deepest Program", () => {
  const c = chart(), s = sensor();
  let at = 0;
  const file = (/** @type {number} */ min) => () => {
    at = here(); const probe = /** @type {any} */ (s("probe")).param("k", { value: 1, min }).rate(1);
    const panel = /** @type {any} */ (c("panel")).series(probe).width(2);
    return /** @type {any} */ (c("board")).series(panel).width(3);
  };
  const ok = /** @type {any} */ (run(file(0), { args: { "probe.rate:0": 9, "panel.width:0": 4 } }));
  assert.deepEqual(ok.diagnostics, []);
  assert.deepEqual([ok.programs.probe.record.rate, ok.programs.panel.record.width, ok.record.width], [9, 4, 3]);
  const bad = run(file(5));
  assert.deepEqual(bad.diagnostics.map((d) => [d.code, d.loc.start.line]), [["B004", at]], JSON.stringify(bad.diagnostics.map((d) => d.message)));
});

test("the returned Program holding itself, or held back by one it holds, is one B004 at the handing over", () => {
  const c = chart();
  let at = 0;
  const self = run(() => { const a = /** @type {any} */ (c("a")).width(1); at = here(); a.series(a); return a; });
  assert.deepEqual(self.diagnostics.map((d) => [d.code, d.loc.start.line]), [["B004", at]], JSON.stringify(self.diagnostics.map((d) => d.message)));
  const ring = run(() => { const a = /** @type {any} */ (c("a")).width(1), b = /** @type {any} */ (c("b")).width(1); a.series(b); at = here(); b.series(a); return a; });
  assert.deepEqual(ring.diagnostics.map((d) => [d.code, d.loc.start.line]), [["B004", at]], JSON.stringify(ring.diagnostics.map((d) => d.message)));
});

test("siteOf takes the <program>/<address> form run's args take, on that Program's record", () => {
  const d = drum(), r = router();
  const built = /** @type {any} */ (run(() => {
    const k1 = /** @type {any} */ (d("k1")).pad("kick", { tune: 1 }), k2 = /** @type {any} */ (d("k2")).pad("kick", { tune: 1 });
    k1.fill("roll").hits(2);
    k2.fill("roll").hits(3);
    return /** @type {any} */ (r("mix")).instrument(k1).instrument(k2);
  }, { args: { "k2/roll.hits:0": 7 } }));
  assert.equal(built.programs.k2.record.fill[0].hits, 7);
  const site = siteOf(built.programs.k2.record, "arg.k2/roll.hits:0");
  assert.equal(site?.value, 7, "the address the preview was built with names no site, so write-back of it is H011");
  assert.equal(site?.source, 3);
});

/** A returned Program with `n`, a held one without. @param {(mix: any, $: any) => unknown} rest */
const several = (rest) => (/** @type {any} */ $) => {
  const mix = /** @type {any} */ (router()("mix")).param("n", { value: 1 });
  const lead = /** @type {any} */ (tone()("lead")).voice("a", { ratio: 2 });
  mix.instrument(lead);
  return rest(mix, $);
};

test("code that cannot go on with the guess a first build gives is told the read's own refusal", () => {
  const built = run(several((mix, $) => mix.tempo($.nope.length)));
  assert.deepEqual(codes(built.diagnostics), ["B003"], built.diagnostics[0]?.message);
  assert.equal(/** @type {any} */ (run(several((mix, $) => mix.tempo($.n)))).record.tempo, 1);
});

test("`in` on the params of a file of several is judged by the returned Program's Dialect", () => {
  const built = run(($) => {
    const probe = /** @type {any} */ (sensor()("probe")).rate(1);
    const board = /** @type {any} */ (chart()("board")).series(probe);
    return board.width("clock" in /** @type {any} */ ($) ? 2 : 3);
  });
  assert.deepEqual(codes(built.diagnostics), ["B015"], built.diagnostics[0]?.message);
});

test("a host value refused while only a held Program was open, and caught, is judged again for the returned one", () => {
  const built = /** @type {any} */ (run(($) => {
    const lead = /** @type {any} */ (tone()("lead")).param("cutoff", { value: 7, max: 10 }).voice("a", { ratio: 1 });
    try { void /** @type {any} */ ($).cutoff; } catch { /* the held Program's bound */ }
    const mix = /** @type {any} */ (router()("mix")).param("cutoff", { value: 3 });
    return mix.instrument(lead).tempo(/** @type {any} */ ($).cutoff);
  }, { values: { cutoff: 50 } }));
  assert.deepEqual(built.diagnostics.map((/** @type {any} */ d) => d.code), ["B021"], "reading before the returned Program is open is a read of a held Program's param");
});

/** A deck language with two child constructs: a `lead` made later takes the tag a `page` of the same name had. */
const deck = () => /** @type {any} */ (defineGrammar(defineDialect({
  name: "deck", numberType: "f64", text: () => "",
  spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, state: { t: "f64" },
}), {
  root: "deck",
  params: { slot: "param" },
  constructs: {
    deck: { opens: [name()], slots: {
      param: { kind: "decl", args: [name("param"), data({ value: "number" })], as: "params" },
      holds: { kind: "decl", args: [program("part")] },
    } },
    lead: { parent: "deck", opens: [name("lead")], slots: { size: { kind: "decl", args: [data("number")], once: true } } },
    page: { parent: "deck", opens: [name("page")], slots: { size: { kind: "decl", args: [data("number")], once: true } } },
  },
}));

test("an override of a call that is renumbered later, in a file built again for $", () => {
  let runs = 0;
  const file = (/** @type {any} */ $) => {
    runs++;
    const t = /** @type {any} */ (tone()("lead")).voice("a", { ratio: 2 });
    const d = deck()("talk").param("n", { value: 6 }).holds(t);
    d.page("x").size(1);
    d.lead("x").size($.n);
    return d;
  };
  const built = /** @type {any} */ (run(file, { args: { "x~2.size:0": 9 }, values: { n: 4 } }));
  assert.deepEqual(built.diagnostics, []);
  assert.deepEqual([built.record.page.map((/** @type {any} */ p) => p.size), built.record.lead.map((/** @type {any} */ p) => p.size)], [[9], [4]]);
  assert.equal(runs, 3, "to find the returned Program, to answer for it, and to place the override by call order");
});

test("a file of several that stops names the host's unknown value against the returned Program's params", () => {
  // the held Program is opened first, so the params meant are not the first opened Program's
  const file = (/** @type {any} */ $) => {
    const lead = /** @type {any} */ (tone()("lead")).voice("a", { ratio: 2 });
    const mix = /** @type {any} */ (router()("mix")).param("n", { value: 1 }).instrument(lead);
    return mix.tempo($.n).level($.gone, 1);
  };
  assert.throws(() => run(file, { values: { nope: 1 } }), /declares no param 'nope'/);
  assert.deepEqual(codes(run(file, { values: { n: 2 } }).diagnostics), ["B003"]);
});

test("siteOf takes no other Program's name before a slash", () => {
  const built = /** @type {any} */ (run(several((mix) => mix.tempo(2))));
  assert.equal(siteOf(built.record, "arg.mix/mix.tempo:0")?.value, 2);
  assert.equal(siteOf(built.record, "arg.lead/mix.tempo:0"), null);
});

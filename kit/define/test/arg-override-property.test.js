// @ts-nocheck: builder chains are generated, which TypeScript cannot see.
// Issue BpoRVB, the invariant as a property: a Program built with an argument override is accepted or refused exactly
// as the same Program with that value written in its text, with the same diagnostic codes in the same order, and when
// it builds, with the same record. Each Program below writes every overridable argument through `at(address, value)`,
// so one function gives the text as written, the text with one value edited, and the list of its addresses; each
// address is then tried with values that fit and values that do not, by override and by edited text.
// The Dialects: the synth and a lens bench (kit/define's fixtures, neither a founding example), the garden, the
// table, the maze and the particles, and the kit's own fields and data Dialects.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, name, ref, data, opt, run, siteOf } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { synth, lensDecl } from "../fixtures/controls-dialects.js";
import { gardenDef, gardenGrammar } from "../fixtures/garden-dialect.js";
import { program as table } from "../fixtures/table-dialect.js";
import { maze, particles, GRID } from "../fixtures/seams-dialects.js";
import { field } from "../../dialects/fields/index.js";
import { program as dataProgram } from "../../dialects/data/index.js";

const synthG = synth();
const gardenG = gardenGrammar(defineDialect(/** @type {any} */ (gardenDef())));
const mazeG = maze();
const particlesG = particles();
// a lens bench whose checks read the call's own arguments, the record so far and the whole record
const benchG = defineGrammar(defineDialect(/** @type {any} */ (lensDecl())), {
  root: "bench", params: { slot: "param" },
  constructs: {
    bench: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        glass: { kind: "decl", args: [name("glass"), data("number", { min: 1, max: 3 })] },
        surface: {
          kind: "decl",
          args: [data("number", { min: -5000, max: 5000 }), data({ semi: data("number", { min: 0, max: 200 }), "glass?": ref("glass") }), opt(data("string"))],
          check: ({ args: [radius, { semi }] }, ctx) => {
            if (radius !== 0 && Math.abs(radius) < semi) ctx.error("E002", `|radius| ${Math.abs(radius)} is below the semi-diameter ${semi}`, { arg: 0 });
            if (ctx.program.stop !== undefined) ctx.error("E004", "a surface after the stop");
          },
        },
        stop: {
          kind: "decl", args: [data("number", { min: 0 })], once: true,
          check: ({ args: [semi] }, ctx) => { for (const [, o] of ctx.program.surface) if (o.semi < semi) ctx.error("E003", `the stop ${semi} is wider than a surface's semi-diameter ${o.semi}`); },
        },
      },
      check: (record, ctx) => { if (Object.keys(record.glass).length > 2) ctx.error("E005", "a bench holds two glasses"); },
    },
    mount: { parent: "bench", opens: [name()], record: "calls", slots: { ring: { kind: "decl", args: [data("number", { min: 0, max: 100 })] }, lock: { kind: "decl", args: [data("boolean")], once: true } } },
    baffle: { parent: "bench", opens: [name()], slots: { ring: { kind: "decl", args: [data("number", { min: 0, max: 100 })] } } },
  },
});

/**
 * Each Program as a function of `at`: `at(address, value, more?)` stands where the text holds `value`, at the argument
 * (or the place inside it) the address names; `more` are values to try there beside the generic ones.
 * @type {Array<{ name: string, make: (at: (address: string, value: unknown, more?: unknown[]) => any) => ($: any) => unknown }>}
 */
const PROGRAMS = [
  {
    name: "synth: bounds, a once slot, lists, a calls construct, a build-time read of a param",
    make: (at) => ($) => {
      const b = synthG("s").param(at("s.param#0:0", "gain"), at("s.param#0:1", { value: at("s.param#0:1.value", 1), min: 0, max: at("s.param#0:1.max", 2) }, [{ value: 3, min: 0, max: 2 }]))
        .param("n", { value: at("s.param#1:1.value", 2, [0, 3]), min: 0, max: 4 })
        .op(at("s.op#0:0", "a", ["b"]), { ratio: at("s.op#0:1.ratio", 2, [0.25, 16, 16.5]), level: 0.5 })
        .op("b", at("s.op#1:1", { ratio: 3, level: 1 }, [{ ratio: 3 }, { ratio: 3, level: 1, extra: 1 }]))
        .voices(at("s.voices:0", 4, [1.5, 16, 17]))
        .env(at("s.env#0:0", [[0, 0], [0.5, at("s.env#0:0[1][1]", 1)], at("s.env#0:0[2]", [1, 0], [[1], "x"])]))
        .tag(at("s.tag#0:0", "lead")).on(at("s.on#0:0", true));
      // the count of calls is the param's value as build-time code reads it (capped: the tries include 1e9)
      for (let i = 0; i < Math.min($.n, 6); i++) b.k(at(`s.k#${i}:0`, i));
      return b.voice().gain(at("voice.gain#0:0", 0.1, [1, 1.1])).voice().gain(0.2).gain(at("voice~2.gain#1:0", 0.3));
    },
  },
  {
    name: "lens bench: a slot's check on its own arguments, on the record so far and on a later call, names, refs, a construct's check",
    make: (at) => () => benchG("dg").param("field", { value: at("dg.param#0:1.value", 10, [25, 26]), min: 0, max: at("dg.param#0:1.max", 25, [5]) })
      .glass(at("dg.glass#0:0", "bk7", ["sf2", "sf5"]), at("dg.glass#0:1", 1.5, [3, 3.1]))
      .glass(at("dg.glass#1:0", "sf2", ["bk7", "sf5"]), 1.6)
      .surface(at("dg.surface#0:0", 83.6, [44.4, 44.5, -44.4, 0, 6000]), { semi: at("dg.surface#0:1.semi", 44.5, [90, 20, 250]), glass: at("dg.surface#0:1.glass", "bk7", ["sf2", "sf5"]) }, at("dg.surface#0:2", "front"))
      .surface(-120, at("dg.surface#1:1", { semi: 33 }, [{ semi: 33, glass: "nope" }, { semi: 130 }, { semi: 10 }]))
      .stop(at("dg.stop:0", 12, [33, 34, 44.5, 50, -1]))
      .mount("m").ring(at("m.ring#0:0", 5, [100, 101])).lock(at("m.lock#0:0", true)).ring(at("m.ring#1:0", 6))
      .baffle("m").ring(at("m~2.ring#0:0", 7, [100, 101])),
  },
  {
    name: "garden: lambdas held to the free-name rule, a helper, totals and params",
    make: (at) => () => gardenG("g").param(at("g.param#0:0", "rate", ["sun", "twice"]), { value: 1, min: 0, max: at("g.param#0:1.max", 2) })
      .total(at("g.total#0:0", "sun", ["rate", "rain"]))
      .fn("twice", (x) => x * 2)
      .rain(at("g.rain:0", (x) => twice(x) * $.rate + totals.sun, ["(x) => x * 2", "(x) => thrice(x)", "(x) => x * nope", "(x) => x * $.other", "(x) =>", "() => Infinity"]))
      .grow(at("g.grow:0", "(pl, dt) => { pl.height = pl.height + dt; }", [(pl, dt) => { pl.water = dt * k; }, (pl, dt) => { totals.sun += dt; }]))
      .sow((pl, rng) => { pl.water = rng(); }),
  },
  {
    name: "table: a calls construct with state, refs to tables, a oneOf of a number and a lambda, a recordOf of lambdas",
    make: (at) => () => table("p").source(at("p.source#0:0", "sales", ["t", "other"]), at("p.source#0:1", { units: "f64", region: "str" }, [{ units: "f65" }, {}]))
      .param("top", at("p.param#0:1", 3, ["3"]))
      .table("t", "sales").derive(at("t.derive#0:0", "double"), at("t.derive#0:1", (r) => r.units * 2, ["(r) => r.units * $.top", "(r) => r.units * top"]))
      .filter(at("t.filter#0:0", (r) => r.units > 1, ["(r) => abs(r.units) > lim"]))
      .agg(at("t.agg#0:0", { n: at("t.agg#0:0.n", (g) => g.count(), ["(g) => g.count() + free"]) }, [{ n: "(g) => g.count()", m: "(g) => other(g)" }, { n: 5 }]))
      .limit(at("t.limit#0:0", 5, ["() => $.top", "() => missing", "five"]))
      .table("u", "sales").join(at("u.join#0:0", "t", ["u", "v", "sales"])),
  },
  {
    name: "maze: a required once slot, a string list, a control lambda",
    make: (at) => () => mazeG("m").param("speed", { value: at("m.param#0:1.value", 2) })
      .grid(at("m.grid:0", GRID, [["#"], [1, 2], "###"]))
      .tick(at("m.tick:0", 0.125, [0.01, 0.001, 1, 2]))
      .control(at("m.control:0", (pl, pad) => { pl.dx = pad.left ? -1 : 0; }, ["(pl, pad) => { pl.dx = speed; }", "(pl, pad) => { pl.dx = $.speed; }"])),
  },
  {
    name: "particles: a child construct's once lambdas",
    make: (at) => () => particlesG("sparks").bounds(at("sparks.bounds:0", { width: at("sparks.bounds:0.width", 160), height: 144 }, [{ width: 160 }]))
      .emitter("pop", { x: 80, y: 72 })
      .rate(at("pop.rate:0", (t, live) => 10, ["(t, live) => rateOf(t)"]))
      .spawn(at("pop.spawn:0", "(p, rng, i) => { p.life = 1; }", ["(p, rng, i) => { p.life = life; }"])),
  },
  {
    name: "fields: a param's check, its fit to its own declaration, and the field's check of params against helpers",
    make: (at) => () => field("swirl").param(at("swirl.param#0:0", "angle", ["t", "aspect", "wave", "tint", "length"]), at("swirl.param#0:1", { value: at("swirl.param#0:1.value", 2.4, [7, -1]), min: 0, max: at("swirl.param#0:1.max", 6.28, [1]) }, [{ image: true }, { image: false }, { value: "a", options: ["a", "b"] }, { value: "c", options: ["a", "b"] }, { value: true }]))
      .param("tint", { value: at("swirl.param#1:1.value", "warm", ["cool", "hot"]), options: at("swirl.param#1:1.options", ["warm", "cool"], [["cool"], []]) })
      .fn("wave", (x) => sin(x))
      .pixel(at("swirl.pixel:0", (uv, u) => vec4(wave(uv.x * u.angle), uv.y, 0, 1), ["(uv, u) => vec4(uv.x, uv.y, 0, 1)", "(uv, u) => vec4(ripple(uv.x), uv.y, 0, 1)", "(uv, u) => Infinity"])),
  },
  {
    name: "data: a source's check, params of three kinds, a table's steps and a chart",
    make: (at) => () => dataProgram("report").source(at("report.source#0:0", "sales", ["by", "trend"]), at("report.source#0:1", { csv: "sales.csv", columns: at("report.source#0:1.columns", { region: "str", units: "f64" }, [{ region: "int" }, { region: "str" }]) }, [{ csv: "sales.csv" }, { csv: 5 }]))
      .param("top", { value: at("report.param#0:1.value", 3, [0, 11]), min: at("report.param#0:1.min", 1, [5]), max: 10 })
      .param("pick", at("report.param#1:1", { value: "east", options: ["east", "west"] }, [{ value: "north", options: ["east", "west"] }, { value: true }]))
      .table("by", at("by.(opens)#0:1", "sales")).filter(at("by.filter#0:0", (r) => r.units > $.top, ["(r) => r.units > cut", "(r) => r.units > 1"]))
      .sort(at("by.sort#0:0", "units", ["-units", "region"]), "region").limit(at("by.limit#0:0", 5, ["5"]))
      .chart("trend", "by").mark(at("trend.mark:0", "bar", ["pie", "line"])).x(at("trend.x:0", "region", ["() => $.pick", "() => nope"]), at("trend.x:1", { type: "ordinal" }, [{ type: "log" }, { bins: 3 }])),
  },
];

/** Values to try at a place, from the kind of value its text holds. @param {unknown} v */
function generic(v) {
  if (typeof v === "number") return [v, v + 1, v / 2, -v, 0, 0.5, 1e9, -1e9, NaN, Infinity, "7", null, undefined, true];
  if (typeof v === "string") return [v, "fresh", "9bad", "", 5, null, undefined, "a b"];
  if (typeof v === "boolean") return [true, false, "true", 0];
  if (typeof v === "function") return [v, "(x) => x", "() => 1", "not a lambda (", 5, null, (x) => x + unknownName];
  if (Array.isArray(v)) return [v, [], [v[0]], null, 5, {}];
  return [v, {}, null, 5, [], "x"];
}

/** A Program's addresses, each with the text's value and the values to try. @param {(typeof PROGRAMS)[number]} p */
function placesOf(p) {
  /** @type {Map<string, { value: unknown, tries: unknown[] }>} */
  const places = new Map();
  run(p.make((address, value, more = []) => { places.set(address, { value, tries: [...more, ...generic(value)] }); return value; }));
  return places;
}

/** `at` for a text with some values edited. @param {Map<string, unknown>} edits */
const edited = (edits) => (address, value) => (edits.has(address) ? edits.get(address) : value);

/** What a build gave, to compare: every diagnostic's code and severity in order, and the record. @param {() => { record: unknown, diagnostics: any[] }} build */
function outcome(build) {
  try {
    const r = build();
    return { codes: r.diagnostics.map((d) => `${d.code}${d.severity === "warning" ? " (warning)" : ""}`), built: r.record !== null, record: r.record };
  } catch (e) {
    // the host's mistake (a TypeError from run) or the Program's own code throwing: the same either way
    return { threw: e instanceof TypeError ? "TypeError" : e.constructor.name };
  }
}

/** A value as a record holds it: a lambda as its text. @param {unknown} v @returns {unknown} */
const asRecorded = (v) => (typeof v === "function" ? String(v) : Array.isArray(v) ? v.map(asRecorded) : v !== null && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, asRecorded(x)])) : v);

const show = (v) => (typeof v === "function" ? String(v) : typeof v === "number" || v === undefined ? String(v) : JSON.stringify(v));

/** What a part in a workbench file is handed for `$`: a workbench has no params, so build-time code gets a literal (the synth reads `$.n`). */
const PART_PARAMS = Object.freeze({ n: 2 });

for (const p of PROGRAMS) {
  test(`property, ${p.name}: the text as written builds, and every address it writes names its value`, () => {
    const places = placesOf(p);
    const r = run(p.make(edited(new Map())));
    assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), [], "the Program as written");
    for (const [address, { value }] of places) {
      if (address.includes("(opens)")) continue;
      const site = siteOf(r.record, `arg.${address}`);
      assert.ok(site, `${address} is a site of the built record`);
      assert.deepEqual(site.value, asRecorded(value), address);
    }
  });

  test(`property, ${p.name}: one argument overridden is the text with that value written`, () => {
    let accepted = 0, refused = 0;
    for (const [address, { tries }] of placesOf(p)) {
      for (const value of tries) {
        const text = outcome(() => run(p.make(edited(new Map([[address, value]])))));
        const over = outcome(() => run(p.make(edited(new Map())), { args: { [address]: value } }));
        if (address.includes("(opens)")) { assert.equal(over.threw, "TypeError", "an opening argument has no address"); continue; }
        assert.deepEqual(over, text, `${address} = ${show(value)}: the override (actual) against the edited text (expected)`);
        if (text.built) accepted++; else refused++;
      }
    }
    assert.ok(accepted > 5 && refused > 5, `the sample holds values that build (${accepted}) and values that are refused (${refused})`);
  });

  test(`property, ${p.name}: two arguments overridden at once are the text with both written`, () => {
    const places = [...placesOf(p)].filter(([a]) => !a.includes("(opens)"));
    // a fixed walk over the pairs: every address meets a few others, each with a value that fits and one that may not
    let n = 0;
    for (let i = 0; i < places.length; i++) {
      for (const step of [1, 3]) {
        const [a, pa] = places[i];
        const [b, pb] = places[(i + step) % places.length];
        // a place inside the other's argument is put in after it (the order the host gave), which a text cannot say twice
        if (a === b || a.startsWith(b) || b.startsWith(a)) continue;
        for (const k of [0, 1, 2]) {
          const va = pa.tries[(i + k) % pa.tries.length];
          const vb = pb.tries[(i * 7 + k * 3) % pb.tries.length];
          const text = outcome(() => run(p.make(edited(new Map([[a, va], [b, vb]])))));
          const over = outcome(() => run(p.make(edited(new Map())), { args: { [a]: va, [b]: vb } }));
          assert.deepEqual(over, text, `${a} = ${show(va)} and ${b} = ${show(vb)}`);
          n++;
        }
      }
    }
    assert.ok(n > 10, `${n} pairs`);
  });

  test(`property, ${p.name}: an override into a workbench file's part is that file's text with that value written`, () => {
    const check = (file, options) => {
      try {
        return { codes: run(file, options).diagnostics.map((d) => `${d.code}${d.severity === "warning" ? " (warning)" : ""}`) };
      } catch (e) { return { threw: e.constructor.name }; }
    };
    for (const [address, { tries }] of placesOf(p)) {
      if (address.includes("(opens)")) continue;
      // the workbench's checks (lowering each part) cost more than a build: the first few values at each place
      for (const value of tries.slice(0, 4)) {
        const text = check(() => workbench("w").part(p.make(edited(new Map([[address, value]])))(PART_PARAMS)).show("state"));
        const over = check(() => workbench("w").part(p.make(edited(new Map()))(PART_PARAMS)).show("state"), { args: { [address]: value } });
        assert.deepEqual(over, text, `${address} = ${show(value)}`);
      }
    }
  });
}

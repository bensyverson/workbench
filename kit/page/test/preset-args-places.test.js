// @ts-nocheck: the fixture Grammar is built at run time, so its builder chains are untyped.
// An argument edit held as an override (a preview's rebuild, or any build with `args`) across a build-time param, where
// the text alone does not name one call: a loop or a helper reaches one place several times, instances of one name are
// numbered in the order made, and two files may call at one line and column. An edit never moves, merges or comes back:
// it stays on its own call or is dropped and said (N020). The fixture is a shelf of weights.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../../run/index.js";
import { data, name, defineDialect, defineGrammar, defineRuntime, exact, withScope } from "../../define/index.js";
import { examplePreset } from "../index.js";

const dialect = defineDialect({
  name: "shelf", numberType: "f64", text: () => "", types: {}, spaces: { s: { pure: true } },
  objects: { Params: { label: "the params ($)", members: {} } }, globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } }, slots: { k: { params: [], returns: "f64", space: "s" } },
  params: { object: "Params", name: "$" },
  environment: (program) => ({ objects: { Params: { members: Object.fromEntries(Object.keys(program.params ?? {}).map((p) => [p, "f64"])) } } }),
  state: { held: "str" }, frames: { px: { dims: 2, note: "pixels" } }, ports: { out: {}, in: {} },
});
const weight = { kind: "decl", args: [data({ grams: data("number", { min: 1, max: 99 }), label: "string" })] };
const grammar = defineGrammar(dialect, {
  root: "shelf", params: { slot: "param" },
  constructs: {
    shelf: { opens: [name()], slots: { param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" }, weight } },
    bin: { parent: "shelf", opens: [data("string")], slots: { load: weight } },
  },
});
const told = (w) => `${w.label}:${w.grams}`;
const runtime = defineRuntime(grammar, {
  clock: () => ({ tick: 1 / 4 }),
  init: (record) => ({ held: [...(record.weight ?? []).map(told), ...(record.bin ?? []).flatMap((b) => (b.load ?? []).map(told))].join(" ") }),
  step: (s) => s,
});

const shelf = () => grammar("s").param("n", { value: 2, min: 0, max: 5 });

/** A run of `program` with `args` edited in at 0.25, then the param `n` set to each of `sets`. */
function edited(program, args, sets, build = {}) {
  const p = examplePreset("shelf", program, build);
  assert.ok(p.composed, JSON.stringify(p.diagnostics));
  const run = createRun(p.composed, { runtimes: [runtime], build: p.build });
  run.input({ kind: "rebuild", T: 0.25, part: "s", record: p.build("s", {}, { args }) });
  run.runUntil(0.3);
  const states = [run.state("s").held];
  sets.forEach((value, i) => {
    run.input({ kind: "param", T: 0.5 + i / 4, part: "s", name: "n", value });
    run.runUntil(0.6 + i / 4);
    states.push(run.state("s").held);
  });
  const said = run.diagnostics.filter((d) => d.code === "N020").map((d) => /arg\.(\S+) was made on/.exec(d.message)?.[1]);
  const again = replay(p.composed, { runtimes: [runtime], build: p.build }, JSON.parse(JSON.stringify(run.record())));
  assert.equal(again.ok, true, JSON.stringify(again.diagnostics));
  return { states, said, others: run.diagnostics.filter((d) => d.code !== "N020"), run, p };
}

const looped = ($) => {
  let c = shelf();
  for (let i = 0; i < $.n; i++) c = c.weight({ grams: 1, label: `w${i}` });
  return c;
};

test("edits on a loop's calls stay each on its own while the loop runs as often", () => {
  const r = edited(looped, { "s.weight#0:0.grams": 11, "s.weight#1:0.grams": 22 }, [2]);
  assert.equal(r.states.at(-1), "w0:11 w1:22");
  assert.deepEqual(r.said, []);
});

test("a loop that shrinks drops its edits, each said: two never become one", () => {
  const r = edited(looped, { "s.weight#0:0.grams": 11, "s.weight#1:0.grams": 22 }, [1, 2]);
  assert.deepEqual(r.states.slice(1), ["w0:1", "w0:1 w1:1"]);
  assert.deepEqual(r.said, ["s.weight#0:0.grams", "s.weight#1:0.grams"]);
});

test("an edit on the iteration a loop loses is dropped and said", () => {
  const r = edited(looped, { "s.weight#1:0.grams": 22 }, [1]);
  assert.equal(r.states.at(-1), "w0:1");
  assert.deepEqual(r.said, ["s.weight#1:0.grams"]);
});

test("a filtered loop that drops an earlier item does not hand the edit to a neighbor", () => {
  const filtered = ($) => {
    let c = shelf();
    for (const label of ["a", "b", "c"].filter((x) => !($.n === 1 && x === "a"))) c = c.weight({ grams: 1, label });
    return c;
  };
  const r = edited(filtered, { "s.weight#1:0.grams": 22 }, [1]);
  assert.equal(r.states.at(-1), "b:1 c:1");
  assert.deepEqual(r.said, ["s.weight#1:0.grams"]);
});

test("a loop of one iteration that grows drops the edit and says so", () => {
  const r = edited(looped, { "s.weight#0:0.grams": 22 }, [1]);
  const grown = edited(($) => { let c = shelf(); for (let i = 1; i < $.n; i++) c = c.weight({ grams: 1, label: `w${i}` }); return c; }, { "s.weight#0:0.grams": 22 }, [4]);
  assert.equal(r.states.at(-1), "w0:1");
  assert.equal(grown.states.at(-1), "w1:1 w2:1 w3:1");
  assert.deepEqual(grown.said, ["s.weight#0:0.grams"]);
});

test("a loop's edit follows its ordinal when calls elsewhere move its address", () => {
  const after = ($) => {
    let c = shelf();
    if ($.n > 2) c = c.weight({ grams: 9, label: "first" });
    for (const label of ["a", "b"]) c = c.weight({ grams: 1, label });
    return c;
  };
  const r = edited(after, { "s.weight#1:0.grams": 22 }, [3]);
  assert.equal(r.states.at(-1), "first:9 a:1 b:22");
  assert.deepEqual(r.said, []);
});

test("two edits whose calls trade addresses each stay with their call", () => {
  const traded = ($) => {
    let c = shelf();
    const one = () => (c = c.weight({ grams: 1, label: "one" }));
    const two = () => (c = c.weight({ grams: 2, label: "two" }));
    if ($.n > 2) { two(); one(); } else { one(); two(); }
    return c;
  };
  const r = edited(traded, { "s.weight#0:0.grams": 11, "s.weight#1:0.grams": 22 }, [3]);
  assert.equal(r.states.at(-1), "two:22 one:11");
  assert.deepEqual(r.said, []);
});

const bin = (c, label) => c.bin(label).load({ grams: 1, label });

test("instances made at one place and renumbered: the edit is dropped, not handed to the instance that takes its tag", () => {
  const bins = ($) => {
    let c = shelf();
    for (const label of ["a", "b"].slice($.n === 1 ? 1 : 0)) c = bin(c, label);
    return c;
  };
  const r = edited(bins, { "bin.load#0:0.grams": 11 }, [1]);
  assert.equal(r.states.at(-1), "b:1");
  assert.deepEqual(r.said, ["bin.load#0:0.grams"]);
});

test("an edit follows its call to the tag its instance is renumbered to", () => {
  const added = ($) => {
    let c = shelf();
    if ($.n > 2) c = c.bin("extra").load({ grams: 9, label: "extra" });
    return c.bin("kept").load({ grams: 1, label: "kept" });
  };
  const r = edited(added, { "bin.load#0:0.grams": 11 }, [3, 2]);
  assert.deepEqual(r.states.slice(1), ["extra:9 kept:11", "kept:11"]);
  assert.deepEqual(r.said, []);
});

/** A module of its own, as a loaded file is: its calls are placed in it. */
const moduleOf = (text) => import(`data:text/javascript;base64,${Buffer.from(text).toString("base64")}`);

test("a call at the same line and column of another file is another call", async () => {
  const mine = await moduleOf(withScope(`export const make = (g, other) => ($) => {
  const c = g("s").param("n", { value: 2, min: 0, max: 5 });
  return $.n > 2 ? other(c) : own(c);
};
const own = (c) =>
  c.weight({ grams: 10, label: "own" });
`));
  const other = await moduleOf(`// a file laid out so its call stands where the Program's own does


export const other =
  (c) =>
  c.weight({ grams: 20, label: "other" });
`);
  const r = edited(mine.make(grammar, other.other), { "s.weight#0:0.grams": 55 }, [3]);
  assert.equal(r.states[0], "own:55");
  assert.equal(r.states.at(-1), "other:20");
  assert.deepEqual(r.said, ["s.weight#0:0.grams"]);
});

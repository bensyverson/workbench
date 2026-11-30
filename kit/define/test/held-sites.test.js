// fileSiteOf on the record `run` gave a file's Program: an `arg.` address also reaches the calls of the Programs it holds,
// by the rule `run`'s `args` places an override by, so what a page can name it can preview and write back.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, siteOf, fileSiteOf, defineGrammar, defineDialect, exact, name, data, program, opt } from "../index.js";

const dialect = (/** @type {string} */ id) => defineDialect({ name: id, numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, state: { t: "f64" }, text: () => "" });
/** A language with a bounded number and a child of its own name, so two Programs can have calls at one tag. */
const unit = () => defineGrammar(dialect("unit"), { root: "unit", constructs: {
  unit: { opens: [name()], slots: { size: { kind: "decl", args: [data("number", { min: 1, max: 9 })], once: true } } },
  pad: { parent: "unit", opens: [name("pad")], slots: { tune: { kind: "decl", args: [data("number"), opt(data("number"))], once: true } } },
} });
const holder = () => defineGrammar(dialect("holder"), { root: "holder", constructs: { holder: { opens: [name()], slots: {
  unit: { kind: "decl", args: [program("unit")] },
  rate: { kind: "decl", args: [data("number")], once: true },
} } } });

/** A holder "top" with two units, each with a pad "x". */
function build() {
  const U = /** @type {any} */ (unit()), H = /** @type {any} */ (holder());
  const built = run(() => H("top")
    .unit(U("low").size(3).pad("x").tune(1))
    .unit(U("high").size(4).pad("x").tune(2))
    .rate(5));
  assert.deepEqual(built.diagnostics, []);
  return { record: /** @type {Record<string, any>} */ (built.record), programs: built.programs };
}

test("an address into a held Program's call is found from the holder's record, with or without the Program's name", () => {
  const { record, programs } = build();
  const inHeld = siteOf(programs.low.record, "arg.low.size:0");
  assert.ok(inHeld);
  for (const to of ["arg.low.size:0", "arg.low/low.size:0"]) {
    const site = fileSiteOf(record, to);
    assert.deepEqual([site?.value, site?.slot, site?.min, site?.max, site?.calls, site?.loc.start.line], [3, "size", 1, 9, 1, inHeld.loc.start.line], to);
  }
  assert.equal(fileSiteOf(record, "arg.top.rate:0")?.value, 5, "the holder's own call, as before");
  assert.equal(fileSiteOf(record, "arg.top/top.rate:0")?.value, 5);
});

test("an address that calls of two Programs take is no site until a Program is named; a name no Program has is none", () => {
  const { record } = build();
  assert.equal(fileSiteOf(record, "arg.x.tune:0"), null, "both units have a pad x");
  assert.equal(fileSiteOf(record, "arg.low/x.tune:0")?.value, 1);
  assert.equal(fileSiteOf(record, "arg.high/x.tune:0")?.value, 2);
  assert.equal(fileSiteOf(record, "arg.mid/x.tune:0"), null);
  assert.equal(fileSiteOf(record, "arg.mid.size:0"), null);
});

test("a held Program's own record reaches only its own calls, and param. targets are the record's own", () => {
  const { programs } = build();
  assert.equal(siteOf(programs.low.record, "arg.high.size:0"), null);
  assert.equal(siteOf(programs.low.record, "arg.x.tune:0")?.value, 1);
  assert.equal(fileSiteOf(build().record, "param.size"), null);
  assert.equal(siteOf(build().record, "arg.low.size:0"), null, "siteOf is one Program's calls, as before");
});

test("an address two Programs have a call at is no site though only one call has the argument, as run's args refuse it", () => {
  const U = /** @type {any} */ (unit()), H = /** @type {any} */ (holder());
  const file = () => H("top")
    .unit(U("low").pad("x").tune(1))
    .unit(U("high").pad("x").tune(2, 7));
  const record = /** @type {Record<string, any>} */ (run(file).record);
  assert.throws(() => run(file, { args: { "x.tune:1": 5 } }), /is a call of 2 Programs/);
  assert.equal(fileSiteOf(record, "arg.x.tune:1"), null);
  assert.equal(fileSiteOf(record, "arg.high/x.tune:1")?.value, 7, "naming the Program still finds it");
  assert.equal(fileSiteOf(record, "arg.low/x.tune:1"), null, "that call has no such argument");
});

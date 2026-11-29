// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// The tree helpers' revision from the stage 1 dogfood (leaf oP67kO). The language is a printed sheet: stories poured
// into a page of boxes, each box split across or down or holding one story.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, name, ref, data, oneOf, listOf, enumOf, run } from "../index.js";

/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
const lineHere = () => Number([...(new Error().stack ?? "").matchAll(/tree-revision\.test\.js:(\d+)/g)][1]?.[1]);
const POUR = "pour each story into one box: give the second box another story, or leave it empty";

/** @param {{ tip?: unknown, use?: string | null, kinds?: string[] }} [o] */
const sheet = (o = {}) => defineGrammar(defineDialect({ name: "print" }), { root: "sheet",
  shapes: {
    box: oneOf("split", "frame"),
    split: { dir: enumOf(["across", "down"]), parts: listOf("box", { min: 2 }) },
    frame: { "story?": ref("story", { ...(o.use === null ? {} : { use: o.use ?? "once" }), ...(o.tip !== undefined ? { tip: o.tip } : {}) }), "share?": data("number", { min: 1, max: 12, whole: true }) },
    mark: oneOf(...(o.kinds ?? ["crop", "fold", "bleed", "slug", "trim", "gutter"]).map((k) => ({ [k]: "number" }))),
  },
  constructs: {
    sheet: { opens: [name()], slots: {
      story: { kind: "decl", args: [name("story")] },
      page: { kind: "decl", args: [data("box")] },
      cover: { kind: "decl", args: [ref("story", { use: "atMostOnce" })], once: true },
      margin: { kind: "decl", args: [data("number", { min: 0 })] },
      marks: { kind: "decl", args: [data(listOf("mark"))], once: true },
    } },
  } });

const two = (/** @type {any} */ second) => ({ dir: "across", parts: [{ story: "lead" }, second] });

// ---- (1) and finding 9: B019 does not follow a refused call ----

test("a story in a page the kit refused is not also 'never used': one misfit box is one diagnostic", () => {
  const ds = sheet()("s").story("lead").story("side").page(two({ story: "side", share: 99 })).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /key 'parts', item 2, key 'share': 99 is above its max, 12/);
  // the refused call is the only one that could have used them: once it fits, a story left out is said
  assert.deepEqual(codes(sheet()("s").story("lead").story("side").story("extra").page(two({ story: "side", share: 9 })).check()), ["B019"]);
});

test("a refused call that takes no story hides nothing: a story never poured is still B019", () => {
  const ds = sheet()("s").story("lead").story("side").margin(-1).page(two({})).check();
  assert.deepEqual(codes(ds), ["B004", "B019"]);
  assert.match(ds[1].message, /the story 'side' is never used/);
});

test("an override that puts a page out of bounds is refused alone, as the text would be", async () => {
  globalThis.__revisionSheet = sheet();
  const text = `export default ($) => globalThis.__revisionSheet("s").story("lead").story("side").page(${JSON.stringify(two({ story: "side", share: 3 }))});`;
  const fn = (await import(`data:text/javascript;base64,${Buffer.from(text).toString("base64")}`)).default;
  assert.deepEqual(codes(run(fn, {}).diagnostics), []);
  assert.deepEqual(codes(run(fn, { args: { "s.page#0:0.parts[1].share": 99 } }).diagnostics), ["B004"]);
  delete globalThis.__revisionSheet;
});

// ---- finding 8: B018 at the use the text makes second ----

test("B018 is at the second use in the order the calls were made, whatever slot or construct each is in", () => {
  const p = sheet()("s").story("lead");
  const first = lineHere() + 1;
  p.page({ story: "lead" });
  p.cover("lead");
  const ds = p.check();
  assert.deepEqual(codes(ds), ["B018"]);
  assert.equal(ds[0].loc.start.line, first + 1);
  assert.match(ds[0].message, new RegExp(`\\.cover: argument 1: the story 'lead' is used a second time; its first use is in \\.page, argument 1, key 'story' \\(line ${first}\\)`));
  // made the other way round, the page is the second
  const q = sheet()("s").story("lead");
  q.cover("lead");
  q.page({ story: "lead" });
  assert.match(q.check()[0].message, /\.page: argument 1, key 'story': the story 'lead' is used a second time; its first use is in \.cover/);
});

// ---- (4) own words ----

test("ref(ns, { use, tip }) gives B018 and B019 the Grammar's own fix line", () => {
  const p = sheet({ tip: POUR })("s").story("lead").story("side").page(two({ story: "lead" }));
  const ds = p.check();
  assert.deepEqual(codes(ds), ["B018", "B019"]);
  assert.deepEqual(ds.map((d) => d.tip), [POUR, POUR]);
  // without a tip the kit's own lines stand, and a ref that says no tip keeps the kit's line for its own B018
  const plain = sheet()("s").story("lead").story("side").page(two({ story: "lead" })).check();
  assert.match(plain[0].tip, /name each story once/);
  assert.match(plain[1].tip, /name 'side' where a story is used once, or remove its declaration/);
  const cover = sheet({ tip: POUR })("s").story("lead").page(two({})).cover("lead").check();
  assert.deepEqual(codes(cover), ["B018"]);
  assert.match(cover[0].tip, /name each story once/, "the cover's ref carries no tip of its own");
});

test("a tip on a ref is a non-empty string beside use (D011)", () => {
  const d011 = (/** @type {RegExp} */ said) => (/** @type {any} */ e) => e instanceof DefinitionError && e.diagnostics.some((/** @type {any} */ d) => d.code === "D011" && said.test(d.message));
  assert.throws(() => sheet({ tip: 5 }), d011(/tip is the fix line as a string/));
  assert.throws(() => sheet({ tip: " " }), d011(/tip is the fix line as a string/));
  assert.throws(() => sheet({ tip: POUR, use: null }), d011(/tip is said with a B018 or B019, so it goes beside use/));
});

test("a number past its min, max or whole says what to give, as above and below do", () => {
  const tipOf = (/** @type {number} */ share) => sheet()("s").story("lead").page({ story: "lead", share }).check()[0].tip;
  assert.equal(tipOf(0), "give a value of at least 1");
  assert.equal(tipOf(13), "give a value of at most 12");
  assert.equal(tipOf(2.5), "give a whole number");
  assert.equal(sheet()("s").margin(-1).check()[0].tip, "give a value of at least 0");
});

// ---- (5) every form of a oneOf ----

test("a value that fits no form of a oneOf is told every form, each shortened, none cut", () => {
  const ds = sheet()("s").marks([5]).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /fits none of its 6 forms: \{ crop: number \} \| \{ fold: number \} \| \{ bleed: number \} \| \{ slug: number \} \| \{ trim: number \} \| \{ gutter: number \}$/);
  const long = sheet({ kinds: ["aVeryLongKeyThatNamesARegistrationMarkOfThePrinter", "anotherVeryLongKeyThatNamesAColorBarOfThePrinter"] })("s").marks([5]).check();
  assert.match(long[0].message, /fits none of its 2 forms: \{ aVeryLongKeyThatNamesARegistrationMarkOfThePrinter: numbe… \| \{ anotherVeryLongKeyThatNamesAColorBarOfThePrinter: number \}$/);
});

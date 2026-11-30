// Review probes of 907449e (leaf gZxU8R: the seam vocabulary's draw kind deleted), by rev-cut3. A seam that merely
// contains the retired word (a frame, a field, an enum value named Draw) parses, prints, pairs and compares as it
// did; the parser's Event rule and a list's S204, which the deleted branch sat beside, still hold. Green on the
// first run; the first and third tests are green on the parent commit too (the second names the refusal the commit
// added). They pin what a differential found unchanged (6,000 seam texts, of
// which 2,811 parse; 205,464 comparisons; 56,220 pairings with local types).
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseSeam, printSeam, compareSeams, pairLocal, frameOf, framesOf, leavesOf } from "../index.js";

/** @param {string} s */
const ok = (s) => {
  const r = parseSeam(s);
  assert.ok(r.ok, `'${s}' should parse: ${"error" in r ? r.error : ""}`);
  return /** @type {any} */ (r).type;
};
/** @param {string} s */
const bad = (s) => { const r = /** @type {any} */ (parseSeam(s)); assert.equal(r.ok, false, s); return r.error; };

test("a frame, a field and an enum value named Draw are names: each seam prints back as written", () => {
  for (const text of [
    "point2@Draw", "vec2@Draw/s", "f64@Draw", "f64@draw/s", "point1@Draw",
    "'Draw' | 'rest'", "{ Draw: str, draw: bool, drawn: f64@Draw }", "list<{ Draw: point2@Draw }, 8>",
    "Event<{ Draw: 'Draw' | 'erase', at: point2@Draw, image: str = 'none', colors: list<str, 4> }>",
  ]) assert.equal(printSeam(ok(text)), text);
  assert.deepEqual(framesOf(ok("Event<{ Draw: point2@Draw, by: vec2@roll/s, far: f64@Draw }>")), ["Draw", "roll"]);
  assert.deepEqual(leavesOf(ok("{ Draw: point2@Draw, n: f64 }")).map((l) => [l.field, frameOf(l.seam)]), [["Draw", "Draw"], ["n", null]]);
});

test("the word as a type is refused wherever it stands, and the rules beside the deleted branch hold: an Event only at the top, a list's max", () => {
  for (const text of ["Draw<8>@roll", "Draw", "{ a: Draw }", "list<Draw<8>@roll, 2>", "Event<{ a: Draw<8>@roll }>", "Event<Draw<8>@roll>"]) assert.match(bad(text), /'Draw' is not a seam type/, text);
  assert.match(bad("{ e: Event<{ at: point2@roll }> }"), /an Event is a whole port's type/);
  assert.match(bad("list<Event<{ at: point2@roll }>, 2>"), /an Event is a whole port's type/);
  assert.match(bad("Event<point2@roll>"), /Event<R> takes a record/);
  assert.match(bad("list<f64>"), /a list needs its max/);
  assert.deepEqual(compareSeams(ok("list<point2@Draw, 9>"), ok("list<point2@roll, 8>")).problems.map((p) => p.code), ["S204"]);
});

test("across a wire each tagged kind is one leaf of its own kind, a frame named Draw included, and pairs with the local type it always did", () => {
  const cmp = compareSeams(ok("Event<{ at: point2@Draw, by: vec2@Draw, v: vec2@Draw/s, far: f64@Draw, rate: f64@Draw/s, on: point1@beat }>"), ok("Event<{ at: point2@pt, by: vec2@pt, v: vec2@pt/s, far: f64@pt, rate: f64@pt/s, on: point1@s }>"));
  assert.deepEqual(cmp.problems, []);
  assert.deepEqual(cmp.tagged, [
    { field: "at", kind: "point", dims: 2, from: "Draw", to: "pt" },
    { field: "by", kind: "vector", dims: 2, from: "Draw", to: "pt" },
    { field: "v", kind: "vector", dims: 2, from: "Draw", to: "pt", rate: true },
    { field: "far", kind: "quantity", dims: null, from: "Draw", to: "pt" },
    { field: "rate", kind: "quantity", dims: null, from: "Draw", to: "pt", rate: true },
    { field: "on", kind: "point", dims: 1, from: "beat", to: "s" },
  ]);
  const vec2 = { vec: 2, of: "f64" };
  assert.equal(pairLocal(ok("point2@Draw"), /** @type {any} */ (vec2)), null);
  assert.equal(pairLocal(ok("point1@Draw"), "f64"), null);
  assert.equal(pairLocal(ok("{ Draw: point2@Draw, draw: bool }"), /** @type {any} */ ({ struct: { Draw: vec2, draw: "bool" } })), null);
  assert.equal(pairLocal(ok("'Draw' | 'rest'"), /** @type {any} */ ({ enum: ["rest", "Draw"] })), null);
  assert.match(String(pairLocal(ok("point2@Draw"), "f64")), /pairs with a vector\(2, "f64"\) type, not f64/);
});

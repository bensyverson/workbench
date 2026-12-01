import test from "node:test";
import assert from "node:assert/strict";
import { parsePlist, PlistError } from "../checker/plist.js";
import { glyphsOf, flatCoordinates, inkArea } from "../checker/glyphs.js";

test("a dictionary, an array, quoted and bare strings", () => {
  const v = parsePlist(`{ a = 1; b = ( x, "y z", ); c = { d = "e\\"f"; }; .appVersion = "3000"; }`);
  assert.deepEqual(v, { a: "1", b: ["x", "y z"], c: { d: 'e"f' }, ".appVersion": "3000" });
});

test("comments and a missing last semicolon are read", () => {
  assert.deepEqual(parsePlist(`// a font\n{ a = 1; /* two */ b = 2 }`), { a: "1", b: "2" });
});

test("an empty array and an empty dictionary", () => {
  assert.deepEqual(parsePlist("{ a = (); b = {}; }"), { a: [], b: {} });
});

for (const [name, text] of [
  ["an unterminated string", `{ a = "x; }`],
  ["a missing equals", `{ a 1; }`],
  ["an unclosed dictionary", `{ a = 1;`],
  ["an unclosed array", `{ a = ( 1, 2; }`],
  ["text after the root", `{ a = 1; } extra`],
  ["an empty document", ``],
]) {
  test(`${name} is a PlistError with a position`, () => {
    assert.throws(() => parsePlist(text), (e) => e instanceof PlistError && Number.isInteger(e.line) && Number.isInteger(e.column));
  });
}

const FONT = `{
glyphs = (
{ glyphname = l; layers = ( { layerId = m01; width = 240; paths = ( { closed = 1; nodes = ( "70 0 LINE", "154 0 LINE", "154 720 LINE", "70 720 LINE" ); } ); } ); unicode = 006C; },
{ glyphname = o; layers = ( { layerId = m01; width = 500; paths = ( { closed = 1; nodes = ( "0 0 OFFCURVE", "1 1 OFFCURVE", "2 2 CURVE", "9 9 LINE" ); }, { closed = 0; nodes = ( "1 1 LINE" ); } ); } ); }
);
}`;

test("glyphsOf reads names, widths, paths and typed nodes", () => {
  const g = glyphsOf(parsePlist(FONT));
  assert.deepEqual(g.map((x) => x.name), ["l", "o"]);
  assert.equal(g[0].width, 240);
  assert.deepEqual(g[0].paths[0].nodes[1], { x: 154, y: 0, type: "LINE" });
  assert.equal(g[0].paths[0].closed, true);
  assert.equal(g[1].paths[1].closed, false);
  assert.equal(g[1].paths[0].nodes[0].type, "OFFCURVE");
});

test("glyphsOf says what is missing: no glyphs array, a glyph without a name", () => {
  assert.throws(() => glyphsOf({}), /glyphs/);
  assert.throws(() => glyphsOf({ glyphs: [{}] }), /glyphname/);
});

test("flatCoordinates lists every coordinate by glyph, and inkArea is a rectangle's area", () => {
  const g = glyphsOf(parsePlist(FONT));
  assert.deepEqual(flatCoordinates(g)[0], ["l", [70, 0, 154, 0, 154, 720, 70, 720]]);
  assert.equal(Math.abs(inkArea(g[0])), 84 * 720);
});

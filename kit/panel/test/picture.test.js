import assert from "node:assert/strict";
import { test } from "node:test";
import { inflateSync } from "node:zlib";
import { FONT } from "../font.js";
import { SCROLLBAR } from "../layout.js";
import { PALETTE, picture } from "../picture.js";
import { COLORS } from "../props.js";
import { inspect } from "../solve.js";
import { ui as typed } from "../ui.js";

const ui = /** @type {any} */ (typed);
const cell = { width: 100, height: 60 };
const draw = (/** @type {any} */ node, size = cell) => picture(inspect(node, size));

/** Reads back a palette PNG with unfiltered rows. @param {Uint8Array} bytes */
function decode(bytes) {
  const view = Buffer.from(bytes);
  assert.equal(view.subarray(1, 4).toString(), "PNG");
  const chunks = new Map();
  for (let at = 8; at < view.length;) {
    const length = view.readUInt32BE(at);
    chunks.set(view.subarray(at + 4, at + 8).toString(), view.subarray(at + 8, at + 8 + length));
    at += 12 + length;
  }
  const width = chunks.get("IHDR").readUInt32BE(0);
  const height = chunks.get("IHDR").readUInt32BE(4);
  const raw = inflateSync(chunks.get("IDAT"));
  const palette = chunks.get("PLTE");
  const names = Object.keys(PALETTE);
  assert.equal(palette.length, names.length * 3);
  assert.equal(raw.length, (width + 1) * height);
  return {
    width, height,
    /** The color name at an image pixel. @param {number} x @param {number} y */
    at: (x, y) => names[raw[y * (width + 1) + 1 + x]],
    /** The names of the colors inside a rect of layout px, the cell's own, past the picture's margin. @param {number} x @param {number} y @param {number} w @param {number} h */
    in(x, y, w, h) {
      const found = new Set();
      for (let j = (y + 10) * 2; j < (y + h + 10) * 2; j++) for (let i = (x + 10) * 2; i < (x + w + 10) * 2; i++) found.add(this.at(i, j));
      return found;
    },
    all: () => new Set(Array.from(raw).filter((_, i) => i % (width + 1)).map((i) => names[i])),
  };
}

test("the font holds the ranges the picture needs, 10 by 20", () => {
  assert.equal(FONT.width, 10);
  assert.equal(FONT.height, 20);
  for (const ch of "A~éΩЯ…→≤─█") assert.ok(FONT.glyphs.has(/** @type {number} */ (ch.codePointAt(0))), ch);
  assert.ok(!FONT.glyphs.has(0x6f22));
});

test("every color name has a value in the picture", () => {
  for (const name of COLORS) assert.ok(name in PALETTE, name);
});

test("a clean panel is one PNG at 2x, its text drawn where the solver put it, nothing marked", async () => {
  const out = await draw(ui.col({}, ui.text("hello")));
  assert.deepEqual(out.map((p) => [p.suffix, p.problems, p.cut]), [["", [], false]]);
  const image = decode(out[0].png);
  assert.deepEqual([image.width, image.height], [240, 160]);
  assert.deepEqual([out[0].width, out[0].height], [240, 160]);
  assert.ok(image.in(0, 0, 35, 15).has("ink"));
  assert.ok(!image.in(40, 0, 60, 60).has("ink"));
  assert.ok(!image.all().has("mark"));
});

test("the colors are the theme's: backgrounds, text, buttons, bars", async () => {
  const image = decode((await draw(ui.col({ background: "shade" },
    ui.text("warn", { color: "warn" }),
    ui.button("go", { tone: "good", send: { param: "p", value: 1 } }),
    ui.meter({ min: 0, max: 1, value: 1, tone: "bad" }))))[0].png);
  assert.deepEqual([...image.in(0, 0, 100, 15)].sort(), ["shade", "warn"]);
  assert.ok(image.in(0, 15, 30, 19).has("good"));
  assert.ok(image.in(0, 34, 100, 15).has("bad"));
});

test("a problem is outlined and numbered as the text numbers it", async () => {
  const out = await draw(ui.col({}, ui.text("x".repeat(40))));
  assert.deepEqual(out[0].problems, [1]);
  assert.ok(decode(out[0].png).all().has("mark"));
});

test("all the content is drawn: past the cell, with the cell's edge marked", async () => {
  const [out] = await draw(ui.col({}, ...Array.from({ length: 8 }, (_, i) => ui.text(`line ${i}`))));
  const image = decode(out.png);
  assert.equal(image.height, (120 + 20) * 2);
  assert.ok(image.in(0, 105, 60, 15).has("ink"));
  assert.ok(image.in(0, 55, 100, 10).has("edge"), "the cell's edge");
});

test("a scrolling box is marked, and all it holds is drawn beside the cell, with where its view ends", async () => {
  const lines = Array.from({ length: 10 }, (_, i) => ui.text(`line ${i}`));
  const [out] = await draw(ui.col({ height: "fill" }, ui.col({ height: "fill", scroll: true }, ...lines), ui.text("foot")));
  const image = decode(out.png);
  // What a person sees first: three lines and the foot; the rest of the list is not drawn over the foot.
  assert.ok(image.in(0, 45, 35, 15).has("ink"), "the foot");
  // the bar fills the gutter: its thumb at the top, its track below
  assert.deepEqual([...image.in(100 - SCROLLBAR, 0, SCROLLBAR, 4)], ["edge"], "the thumb");
  assert.deepEqual([...image.in(100 - SCROLLBAR, 30, SCROLLBAR, 4)], ["shade"], "the track");
  // Beside it, the whole list: its last line, under a label, below where the view ends.
  assert.ok(image.width > (100 + 20) * 2);
  assert.ok(image.height >= (150 + 20) * 2);
  assert.ok(image.in(116, 15 + 135, 35, 15).has("ink"), "the last line of the list");
  assert.ok(image.in(116, 15 + 43, 100, 4).has("edge"), "where the view ends");
});

test("a problem below what a scrolling box shows is outlined where the box is drawn whole", async () => {
  const [out] = await draw(ui.col({ height: "fill", scroll: true }, ui.space({ height: 100 }), ui.text("x".repeat(40))));
  assert.deepEqual(out.problems, [1]);
  const image = decode(out.png);
  assert.ok(image.in(116, 15 + 98, 100, 19).has("mark"), "outlined beside the cell");
});

test("a tab that is not shown gets its own picture", async () => {
  const out = await draw(ui.tabs({ labels: ["a", "b", "c"] }, ui.text("1"), ui.text("2"), ui.text("3")));
  assert.deepEqual(out.map((p) => p.suffix), ["", "tab2", "tab3"]);
});

test("a header row and a character the font lacks are drawn", async () => {
  const [out] = await draw(ui.col({ height: "fill", scroll: true }, ui.grid({ columns: ["fill"] },
    ui.gridRow({ header: true, line: "bottom" }, ui.text("漢")),
    ui.gridRow({}, ui.text("a")))));
  const image = decode(out.png);
  assert.ok(image.in(0, 0, 11, 15).has("ink"));
  assert.ok(image.in(0, 14, 100, 1).has("hair"));
});

test("a content too long to draw is cut, and says so", async () => {
  const [out] = await draw(ui.col({}, ui.space({ height: 100000 }), ui.text("end")));
  assert.equal(out.cut, true);
  assert.ok(out.height <= (4000 + 20) * 2);
});

test("more scrolling boxes than can be drawn side by side says it is cut", async () => {
  const scroller = () => ui.col({ width: 40, height: 20, scroll: true }, ui.text("a"), ui.text("b"));
  const [out] = await draw(ui.row({}, ...Array.from({ length: 55 }, scroller)), { width: 2200, height: 30 });
  assert.equal(out.cut, true);
});

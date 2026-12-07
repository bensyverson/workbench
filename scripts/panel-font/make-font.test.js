import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { FONT } from "../../kit/panel/font.js";
import { subset } from "./make-font.js";
import { rustFont } from "./make-rust-font.js";

const glyph = (/** @type {number} */ cp, /** @type {number[]} */ rows = new Array(20).fill(0x3ff)) =>
  `STARTCHAR c\nENCODING ${cp}\nBBX 10 20 0 -4\nBITMAP\n${rows.map((bits) => `${(bits << 6).toString(16).padStart(4, "0")}\n`).join("")}ENDCHAR\n`;
const bdf = (/** @type {string} */ notice, /** @type {string[]} */ glyphs) => `FONTBOUNDINGBOX 10 20 0 -4\nCOPYRIGHT "${notice}"\n${glyphs.join("")}`;

test("the generator keeps only glyphs in its ranges", () => {
  const module = subset(bdf("Public domain font.", [glyph(65), glyph(0x6f22)]));
  assert.match(module, /Public domain/);
  assert.match(module, /\[65, 1\]/);
  assert.doesNotMatch(module, /28450|0x6f22/);
});

test("the generator refuses a font that does not say it is public domain", () => {
  assert.throws(() => subset(bdf("All rights reserved.", [glyph(65)])), /public domain/);
});

test("kit/panel/font.js is what the generator writes from the same glyphs", () => {
  const glyphs = [...FONT.glyphs].map(([cp, rows]) => glyph(cp, rows));
  const written = subset(bdf("Public domain font.  Share and enjoy.", glyphs));
  assert.equal(written, readFileSync(new URL("../../kit/panel/font.js", import.meta.url), "utf8"));
});

test("crates/wb-panel/src/font.rs is what make-rust-font.js writes from kit/panel/font.js", () => {
  const written = rustFont(readFileSync(new URL("../../kit/panel/font.js", import.meta.url), "utf8"));
  assert.equal(written, readFileSync(new URL("../../crates/wb-panel/src/font.rs", import.meta.url), "utf8"));
});

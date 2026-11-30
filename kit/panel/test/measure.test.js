import assert from "node:assert/strict";
import { test } from "node:test";
import { textWidth, truncate, unmeasured, wrap } from "../measure.js";

test("a Latin, Greek or Cyrillic character is 0.62 em of 11 px, and a string's width is rounded up", () => {
  assert.equal(textWidth("a"), 7);
  assert.equal(textWidth("αβ"), 14);
  assert.equal(textWidth("Жж"), 14);
  assert.equal(textWidth("a".repeat(100)), 682);
  assert.equal(textWidth(""), 0);
  assert.equal(textWidth("é"), 7);
  assert.equal(textWidth("é"), 7);
  assert.equal(textWidth("30°…"), 28);
});

test("a wide or unknown character is 1 em, an emoji 1.37 em", () => {
  assert.equal(textWidth("漢"), 11);
  assert.equal(textWidth("ת"), 11);
  assert.equal(textWidth("→"), 11);
  assert.equal(textWidth("😀"), 16);
});

test("which characters' widths are guesses or unsupported", () => {
  assert.deepEqual(unmeasured("abc ñ 30° … “q” €"), []);
  assert.deepEqual(unmeasured("a漢漢😀"), ["漢", "😀"]);
  assert.deepEqual(unmeasured("שלום").length > 0, true);
  assert.deepEqual(unmeasured("ไทย").length > 0, true);
});

test("wrap breaks at spaces and hyphens, and breaks a word wider than the box anywhere", () => {
  assert.deepEqual(wrap("aaaa bbbb cccc dddd eeee", 100), ["aaaa bbbb cccc", "dddd eeee"]);
  assert.deepEqual(wrap("north-glass-house", 50), ["north-", "glass-", "house"]);
  assert.deepEqual(wrap("abcdefghij", 28), ["abcd", "efgh", "ij"]);
  assert.deepEqual(wrap("漢字漢字", 22), ["漢字", "漢字"]);
  assert.deepEqual(wrap("", 100), []);
});

test("truncate cuts with an ellipsis only what does not fit", () => {
  assert.deepEqual(truncate("abcd", 28), { text: "abcd", clipped: false });
  assert.deepEqual(truncate("abcde", 28), { text: "abc…", clipped: true });
  assert.deepEqual(truncate("abcde", 0), { text: "…", clipped: true });
});

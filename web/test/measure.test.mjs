// web/measure.js answers the core's batched ask with the page's own widths. A fake canvas context stands in for the
// browser; the bytes are the layout crates/wb-abi/tests/it/measure.rs writes and reads.
import { test } from "node:test";
import assert from "node:assert/strict";
import { VERSION, readMeasure, encodeWidths } from "../abi.js";
import { createMeasure, measureInDocument } from "../measure.js";

/** The ask `MeasureJob` encodes, built by hand from the layout abi.js documents. */
function ask(job, items) {
  const enc = new TextEncoder();
  const parts = items.flatMap(([face, text]) => [enc.encode(face), enc.encode(text)]);
  const body = parts.reduce((n, p) => n + p.length, 0);
  const buf = new ArrayBuffer(16 + items.length * 8 + Math.ceil(body / 4) * 4);
  const w = new Uint32Array(buf);
  w.set([VERSION, 1, job, items.length]);
  parts.forEach((p, i) => (w[4 + i] = p.length));
  let at = 16 + items.length * 8;
  const bytes = new Uint8Array(buf);
  for (const p of parts) { bytes.set(p, at); at += p.length; }
  return bytes;
}

test("the ask is read, every string is measured in its own face, and the widths go back in order with the tag", () => {
  const fonts = [];
  const context = {
    set font(v) { fonts.push(v); this.face = v; },
    measureText(t) { return { width: t.length * (this.face.startsWith("700") ? 7 : 6) + 0.5 }; },
  };
  const m = createMeasure(() => context);
  const out = m.answer(ask(41, [["400 11px mono", "name"], ["400 11px mono", "ab"], ["700 11px mono", "ab"], ["700 11px mono", ""]]));
  const w = new Uint32Array(out.buffer, out.byteOffset, out.byteLength / 4);
  assert.deepEqual([...w.subarray(0, 4)], [VERSION, 2, 41, 4]);
  assert.deepEqual([...new Float32Array(out.buffer, out.byteOffset + 16, 4)], [24.5, 12.5, 14.5, 0.5]);
  assert.deepEqual(fonts, ["400 11px mono", "700 11px mono"], "the face is set when it changes, not for every string");
  assert.equal(context.fontKerning, "none");
  assert.equal(context.letterSpacing, "0px");
});

test("a string with characters past the basic plane, and an empty batch, are read", () => {
  const m = createMeasure(() => ({ font: "", measureText: (t) => ({ width: [...t].length }) }));
  const out = m.answer(ask(2, [["f", "a\u{1F600}ä"]]));
  assert.deepEqual([...new Float32Array(out.buffer, 16, 1)], [3]);
  assert.equal(new Uint32Array(m.answer(ask(3, [])).buffer)[3], 0);
});

test("a context is made on the first ask only, and a document makes a canvas", () => {
  let made = 0;
  const m = createMeasure(() => (made++, { font: "", measureText: () => ({ width: 1 }) }));
  assert.equal(made, 0);
  m.answer(ask(1, [["f", "x"]]));
  m.answer(ask(2, [["f", "y"]]));
  assert.equal(made, 1);
  const doc = { createElement: (tag) => ({ getContext: (kind) => (assert.deepEqual([tag, kind], ["canvas", "2d"]), { font: "", measureText: () => ({ width: 9 }) }) }) };
  const out = measureInDocument(doc).answer(ask(5, [["f", "x"]]));
  assert.equal(new Float32Array(out.buffer, 16, 1)[0], 9);
});

test("a message of another version, or one that is not an ask, is refused", () => {
  const bytes = ask(1, [["f", "x"]]);
  const other = bytes.slice();
  other[0] = 5;
  assert.throws(() => readMeasure(other), /version 5/);
  assert.throws(() => readMeasure(encodeWidths(1, [1])), /not a measure job/);
  assert.throws(() => readMeasure(bytes.subarray(0, 18)), /malformed/);
});

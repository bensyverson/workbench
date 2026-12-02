// @ts-nocheck
import { workbench, page } from "kit/workbench";
import { wordlay } from "wordlay";

// Advance of one code point: table for codes below 128, fallback otherwise.
function adv(code, advances, fallback) {
  if (code < 128) {
    return advances[code] ?? fallback;
  }
  return fallback;
}

// The code unit at i, or 0 past the end.
function unit(codes, i) {
  return codes[i] ?? 0;
}

// Width of codes[from..to): one advance per code point (a surrogate pair counts once).
function measure(codes, from, to, advances, fallback) {
  let w = 0;
  let i = from;
  while (i < to) {
    const c = unit(codes, i);
    if (c >= 55296 && c <= 56319 && i + 1 < to && unit(codes, i + 1) >= 56320 && unit(codes, i + 1) <= 57343) {
      w = w + fallback;
      i = i + 2;
    } else {
      w = w + adv(c, advances, fallback);
      i = i + 1;
    }
  }
  return w;
}

// The Program: the `layout` lambda is yours to write. It takes the text, the advance table and the fallback advance and
// returns { total, words } (see task.md); this stub finds no words.
export default () => {
  const doc = wordlay("sandbox")
    .layout((text, advances, fallback) => {
  const codes = text.utf16Codes();
  const words = [];
  const space = adv(32, advances, fallback);
  let pen = 0;
  let total = 0;
  let i = 0;
  while (i < codes.length) {
    if (unit(codes, i) === 32) {
      i = i + 1;
    } else {
      const s = i;
      while (i < codes.length && unit(codes, i) !== 32) {
        i = i + 1;
      }
      const w = measure(codes, s, i, advances, fallback);
      words.push({ text: fromUtf16Codes(codes, s, i), start: s, width: w, x: pen });
      total = pen + w;
      pen = pen + w + space;
    }
  }
  return { total: total, words: words };
});
  return workbench("layout").part(doc)
    .wire(page.out.text, doc.in.text)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 1, cell: "controls" },
      { share: 1, cell: { tabs: [doc.view.words] } },
    ] });
};

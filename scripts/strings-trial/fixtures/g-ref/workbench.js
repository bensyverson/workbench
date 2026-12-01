// @ts-nocheck
import { workbench, page } from "kit/workbench";
import { wordlay } from "wordlay";

// The reference solution of task G: one pass over the UTF-16 code units, a character at a time (a surrogate pair is one
// character), closing a word at each space. Kept ONLY under test/fixtures: the checker's tests use it to prove a correct
// leg passes.
function at(xs, i) { return xs[i] ?? 0; }

export default () => {
  const doc = wordlay("sandbox")
    .layout((text, advances, fallback) => {
      const cs = text.utf16Codes();
      const n = cs.length;
      const words = [];
      const space = advances[32] ?? 0;
      let pen = 0;
      let end = 0;
      let start = 0;
      let width = 0;
      let inWord = false;
      let i = 0;
      while (i <= n) {
        const c = i < n ? at(cs, i) : 32;
        if (c === 32) {
          if (inWord) {
            words.push({ text: fromUtf16Codes(cs, start, i), start: start, width: width, x: pen });
            end = pen + width;
            pen = pen + width + space;
            inWord = false;
            width = 0;
          }
          i = i + 1;
        } else {
          if (!inWord) { inWord = true; start = i; }
          if (c >= 55296 && c <= 56319 && at(cs, i + 1) >= 56320 && at(cs, i + 1) <= 57343) {
            width = width + fallback;
            i = i + 2;
          } else {
            width = width + (c < 128 ? (advances[c] ?? 0) : fallback);
            i = i + 1;
          }
        }
      }
      return { total: end, words: words };
    });
  return workbench("layout").part(doc)
    .wire(page.out.text, doc.in.text)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 1, cell: "controls" },
      { share: 1, cell: { tabs: [doc.view.words] } },
    ] });
};

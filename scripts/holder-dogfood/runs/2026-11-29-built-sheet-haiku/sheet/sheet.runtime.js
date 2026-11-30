import { defineRuntime } from "kit/define";
import { sheet } from "./sheet.grammar.js";

// Line breaking, kept simple: a character's average advance is the face's x-height as a share of its em, so a point of
// text is size * 0.3528 mm * (xHeight / unitsPerEm) wide. Words are filled greedily into the box's inner width.
const advanceMm = (size, m) => size * 0.3528 * (m.xHeight / m.unitsPerEm);

const wrap = (text, maxChars) => {
  const lines = [];
  let line = "";
  for (const word of text.split(" ")) {
    if (line === "") line = word;
    else if (line.length + 1 + word.length <= maxChars) line += " " + word;
    else {
      lines.push(line);
      line = word;
    }
  }
  if (line !== "") lines.push(line);
  return lines;
};

// A box gets an outer width; its margin comes off it on each side. Across splits the inner width evenly; down gives each box all of it.
const setBox = (box, outer, measures, out) => {
  const inner = outer - 2 * (box.margin ?? 0);
  if (box.text !== undefined) {
    const per = advanceMm(box.size, measures[box.face]);
    out.push({ lines: wrap(box.text, Math.max(1, Math.floor(inner / per))) });
  }
  if (box.across !== undefined && box.across.length > 0) {
    for (const c of box.across) setBox(c, inner / box.across.length, measures, out);
  }
  if (box.down !== undefined) {
    for (const c of box.down) setBox(c, inner, measures, out);
  }
};

export const sheetRuntime = defineRuntime(sheet, {
  clock: () => ({ tick: 1 }),
  init: () => ({ texts: [] }),
  step(state, { record, inputs }) {
    const texts = [];
    setBox(record.page, record.width, inputs.measures, texts);
    return { texts };
  },
});

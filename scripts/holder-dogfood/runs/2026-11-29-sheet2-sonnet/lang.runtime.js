import { defineRuntime } from "kit/define";
import { sheet } from "./lang.grammar.js";

const MM_PER_POINT = 25.4 / 72;

// Breaks one text box into lines by its face's measurements. Returns the lines and their height in mm.
// A face gives no letter widths, so a character is taken to be as wide as the face's x-height.
function setText(box, x, y, width, measures) {
  const em = box.size * MM_PER_POINT;
  const unit = em / measures.unitsPerEm;
  const advance = measures.xHeight * unit;
  const ascent = measures.ascent * unit;
  const leading = ascent + Math.abs(measures.descent) * unit;

  const broken = [];
  let line = "";
  for (const word of box.text.split(" ").filter((w) => w !== "")) {
    const longer = line === "" ? word : `${line} ${word}`;
    if (line !== "" && longer.length * advance > width) {
      broken.push(line);
      line = word;                       // a word wider than the box stays whole and sticks out
    } else {
      line = longer;
    }
  }
  if (line !== "") broken.push(line);

  const lines = broken.map((text, i) => ({
    text, face: box.face, weight: box.weight, size: box.size, x, y: y + i * leading + ascent,
  }));
  return { lines, height: broken.length * leading };
}

// Places one box whose outer top left is (x, y). `faces` is inputs.measures: one value per face.
// Pushes its lines into `out` and returns its outer height.
function place(box, x, y, width, faces, out) {
  const margin = box.margin ?? 0;
  const left = x + margin;
  const top = y + margin;
  const inner = width - 2 * margin;
  let height = 0;

  if (box.text !== undefined) {
    const set = setText(box, left, top, inner, faces[box.face]);   // the face's value, as wired in
    for (const l of set.lines) out.push(l);
    height = set.height;
  } else if (box.down !== undefined) {
    for (const child of box.down) height += place(child, left, top + height, inner, faces, out);
  } else {
    const share = inner / box.across.length;
    box.across.forEach((child, i) => {
      height = Math.max(height, place(child, left + i * share, top, share, faces, out));
    });
  }
  return height + 2 * margin;
}

export const sheetRuntime = defineRuntime(sheet, {
  clock: () => ({ frame: true }),        // set the page again each frame, so a changed face shows
  init: () => ({ lines: [], overflows: false }),
  step(state, { record, inputs }) {
    const lines = [];
    const height = place(record.box, 0, 0, record.paper.width, inputs.measures, lines);
    return { lines, overflows: height > record.paper.height };
  },
});

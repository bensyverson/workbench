import { defineRuntime } from "kit/define";
import { sheet } from "./sheet.grammar.js";

const MM_PER_PT = 25.4 / 72;

// The line-breaking rule: a character's average width is the face's x-height, a little wider when heavier.
const charWidth = (box, m) => box.size * MM_PER_PT * (m.xHeight / m.unitsPerEm) * (1 + (box.weight - 400) / 2000);

// Words fill a line while they fit; a word longer than the line has a line to itself.
const breakLines = (text, perLine) => {
  const lines = [];
  let line = "";
  for (const word of text.split(/\s+/).filter((w) => w !== "")) {
    if (line === "") line = word;
    else if (line.length + 1 + word.length <= perLine) line = line + " " + word;
    else { lines.push(line); line = word; }
  }
  if (line !== "") lines.push(line);
  return lines;
};

// Sets one box with its top left at (x, y) in `width`; pushes its lines and returns its height, margins included.
const set = (box, x, y, width, metrics, out) => {
  const margin = box.margin ?? 0;
  const left = x + margin;
  const top = y + margin;
  const inner = Math.max(0, width - 2 * margin);
  let height = 0;
  if ("text" in box) {
    const m = metrics[box.face];
    const lead = box.size * MM_PER_PT * (m.ascent + m.descent) / m.unitsPerEm;
    for (const text of breakLines(box.text, Math.floor(inner / charWidth(box, m)))) {
      out.push({ face: box.face, size: box.size, weight: box.weight, x: left, y: top + height, text });
      height += lead;
    }
  } else if ("across" in box) {
    const share = inner / box.across.length;
    box.across.forEach((child, i) => { height = Math.max(height, set(child, left + i * share, top, share, metrics, out)); });
  } else {
    for (const child of box.down) height += set(child, left, top + height, inner, metrics, out);
  }
  return height + 2 * margin;
};

export const sheetRuntime = defineRuntime(sheet, {
  clock: () => ({ demand: true }),
  init: () => ({ lines: [], height: 0 }),
  step: (state, { record, inputs }) => {
    const lines = [];
    const height = set(record.box, 0, 0, record.width, inputs.metrics, lines);
    return { lines, height };
  },
});

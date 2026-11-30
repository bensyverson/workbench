import { defineRuntime } from "kit/define";
import { layout } from "./layout.grammar.js";

const SIZE = 8;
// a role that names no face is set as if the face were square
const PLAIN = { unitsPerEm: 1000, ascent: 800, descent: 200, xHeight: 500 };

const setLines = (record, metrics) => {
  const lines = [];
  let y = 10;
  for (const t of (record.text ?? []).slice(0, 64)) {
    const m = metrics[t.role] ?? PLAIN;
    y += (SIZE * m.ascent) / m.unitsPerEm;
    lines.push({ words: t.words, y, size: SIZE });
    y += (SIZE * m.descent) / m.unitsPerEm + 2;
  }
  return lines;
};
const stateOf = (record, metrics) => ({ pages: 1, width: record.page.width, height: record.page.height, lines: setLines(record, metrics) });

export const layoutRuntime = defineRuntime(layout, {
  clock: () => ({ demand: true }),
  init: (record) => stateOf(record, {}),
  step: (s, { record, inputs }) => stateOf(record, inputs.metrics),
});

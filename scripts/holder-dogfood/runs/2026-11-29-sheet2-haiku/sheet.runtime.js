import { defineRuntime } from "kit/define";
import { sheet } from "./sheet.grammar.js";

const MM_PER_PT = 0.3528;   // millimetres in a point: a unit, not a key
const ADVANCE_EM = 0.5;     // GUESS: the measures carry no advance widths, so every character is taken as half an em

export const sheetRuntime = defineRuntime(sheet, {
  clock: (record) => ({ demand: true }),
  init: () => ({ lines: [] }),
  step(state, { record, inputs }) {
    const lines = [];

    const setText = (box, width) => {
      const m = inputs.measures[box.face];   // this face's measurements, delivered by its wire
      const pt = box.size * MM_PER_PT;
      const leading = ((m.ascent - m.descent) / m.unitsPerEm) * pt;   // GUESS: descent is negative, as in OpenType
      const maxChars = Math.max(1, Math.floor(width / (ADVANCE_EM * pt)));
      let line = "";
      for (const word of box.text.split(" ")) {
        const next = line === "" ? word : `${line} ${word}`;
        if (next.length > maxChars && line !== "") {
          lines.push({ face: box.face, size: box.size, leading, text: line });
          line = word;
        } else {
          line = next;
        }
      }
      if (line !== "") lines.push({ face: box.face, size: box.size, leading, text: line });
    };

    const place = (box, width) => {
      const inner = width - 2 * (box.margin ?? 0);
      if (box.text !== undefined) setText(box, inner);
      else if (box.across !== undefined) for (const child of box.across) place(child, inner / box.across.length);
      else for (const child of box.down) place(child, inner);
    };

    place(record.page, record.paper.width);
    return { ...state, lines };
  },
});

import { defineRuntime } from "kit/define";
import { roll } from "./roll.grammar.js";

export const rollRuntime = defineRuntime(roll, {
  clock: () => ({ tick: 1 / 8 }),
  events: { in: { cell: 8, scroll: 4 } },
  init: (record) => ({
    head: 0, scroll: 0,
    notes: (record.note ?? []).map((n, i) => ({ pitch: n.row, start: n.start, length: n.length, at: `arg.${record.name}.note#${i}:0.length` })),
  }),
  step: (s, { inputs }) => {
    let notes = s.notes, scroll = s.scroll;
    for (const r of inputs.scroll) scroll = Math.floor(r.value);
    for (const r of inputs.cell) {
      const beat = Math.floor(r.value[0]), row = Math.floor(r.value[1]);
      const hit = notes.findIndex((n) => n.pitch === row && beat >= n.start && beat < n.start + n.length);
      if (hit >= 0) notes = notes.filter((_, i) => i !== hit);
      else if (notes.length < 64) notes = [...notes, { pitch: row, start: beat, length: 1, at: "" }];
    }
    return { head: (s.head + 1) % 64, scroll, notes };
  },
});

import { defineDialect, exact, list, struct } from "kit/define";

// A step sequencer that plays other languages' instruments: it holds them and runs none of them.
export const loopsDialect = defineDialect({
  name: "loops",
  numberType: "f64",
  text: (s) => `beat ${s.beat} played ${s.played}`,
  targets: { js: { accepts: "*", compare: exact() } },
  // each mark as the view draws it: its beat, its row, and the argument a drag of it writes
  state: { beat: "f64", played: "f64", marks: list(struct({ at: "f64", row: "f64", target: "str" }), 64) },
  frames: {
    roll: {
      dims: 2,
      note: "x in beats from the first beat, y in rows, one row per mark, the first mark's row at the top",
      extent: (record) => ({ min: [0, 0], max: [Math.max(1, ...Object.values(record.ring ?? {}).map((r) => r.beats)), Math.max(1, (record.mark ?? []).length)] }),
    },
  },
  ports: { out: { sends: { to: "instrument", note: "what the marks play on that input" } } },
});

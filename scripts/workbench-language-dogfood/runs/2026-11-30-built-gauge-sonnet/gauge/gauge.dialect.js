import { defineDialect, list, opt, struct } from "kit/define";

export const gaugeDialect = defineDialect({
  name: "gauge",
  state: {
    dials: list(struct({
      name: "str", min: "f64", max: "f64",
      limit: "f64",              // in force now
      chosen: opt("f64"),        // the limit a person set while it ran
      value: opt("f64"),         // the latest number sent; null before the first
      level: opt("f64"),         // what the wired value input last read
      over: "bool",              // value > limit
    }), 8),
  },
  frames: {
    panel: {
      dims: 2,
      note: "The panel's picture. x right, y down, origin top left. Dials sit side by side in the order declared, each in a 100 by 100 cell: dial i (from 0) covers x from 100*i to 100*i+100, its hub at [100*i+50, 62], its name at y 80 and its number at y 93. y from 0 to 18 is empty.",
      extent: (record) => ({ min: [0, 0], max: [100 * Object.keys(record.dial).length, 100] }),
    },
  },
  ports: {
    in: {
      reading: { each: "dial", seam: "Event<{ value: f64 }>", note: "A number for this dial; the dial shows the latest one. Use this for a producer that pushes records." },
      level: { each: "dial", seam: "f64", default: 0, note: "The same, for a producer with a value output: each change is shown. Ignored while nothing is wired to it. Wire reading or level to a dial, not both." },
      limit: { seam: "Event<{ key: str, value: f64 }>", note: "Sets the limit of the dial named key, held to that dial's range. The page's limit Control plays it; an unknown key is ignored." },
    },
    out: {
      passed: { each: "dial", seam: "Event<{ value: f64, limit: f64 }>", note: "One record each time this dial goes from at or under its limit to over it, by a new number or a lowered limit. value is what it shows, limit what it passed." },
    },
  },
  text(state) {
    return state.dials.map((d) =>
      `${d.name}: ${d.value === null ? "-" : d.value} (range ${d.min} to ${d.max}, limit ${d.limit})${d.over ? " OVER" : ""}`).join("\n");
  },
});

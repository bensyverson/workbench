import { defineDialect, list, struct } from "kit/define";

const shown = (d) => (d.seen ? String(d.value) : "--");

export const gaugeDialect = defineDialect({
  name: "gauge",
  state: {
    dials: list(struct({
      name: "str", min: "f64", max: "f64",
      declared: "f64",   // the limit as the Program wrote it
      limit: "f64",      // the limit in force (a person may have changed it)
      value: "f64",      // the latest number sent; means nothing while seen is false
      seen: "bool",
      over: "bool",      // value > limit
    }), 8),
  },
  text: (state) => state.dials
    .map((d) => `${d.name}: ${shown(d)} (range ${d.min}..${d.max}, limit ${d.limit})${d.over ? " OVER" : ""}`)
    .join("\n"),
  frames: {
    panel: {
      dims: 2,
      note: "The drawn panel. x right, y down, origin at the top left. Dials sit in one row in the order declared, each in a cell 100 wide and 120 high: dial i (from 0) spans x 100i to 100i+100, its centre is (100i+50, 55), and its name is at y 108.",
      extent: (record) => ({ min: [0, 0], max: [100 * Object.keys(record.dial).length, 120] }),
    },
  },
  ports: {
    in: {
      reading: {
        each: "dial",
        seam: "Event<{ value: f64 }>",
        delivery: { keepLast: 1 },
        note: "A number for this dial. The dial shows the latest one; of several arriving in one step, only the last is read.",
      },
      limit: {
        seam: "Event<{ key: str, value: f64 }>",
        delivery: { keepLast: 8 },
        note: "A new limit for the dial named by key. A person plays it through the Control of the same name.",
      },
    },
    out: {
      passed: {
        each: "dial",
        seam: "Event<{ value: f64, limit: f64 }>",
        note: "One record when this dial goes from at or under its limit to above it, by a new number or a new limit. Nothing is sent when it comes back down.",
      },
    },
  },
});

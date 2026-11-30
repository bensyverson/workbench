import { defineDialect, list, opt, struct } from "kit/define";

// A gauge panel: a few dials, each with a range (min, max) and a limit.
// No lambdas: the Program's dials are plain data, the runtime does the work.
export const gaugeDialect = defineDialect({
  name: "gauge",
  frames: {
    panel: {
      dims: 2,
      note: "x: 0 at the left edge; each dial's bar runs from x 20 (its min) to x 100 (its max), labels sit left of it. y: 0 at the top, each dial 10 units lower than the one before it.",
      extent: (record) => ({ min: [0, 0], max: [100, 10 * Object.keys(record.dial).length] }),
    },
  },
  ports: {
    out: {
      passed: {
        seam: "Event<{ dial: str, value: f64 }>",
        note: "one record when a dial's reading rises above its limit: the dial's name and the reading that passed it. Nothing is pushed while a reading stays above the limit.",
      },
    },
    in: {
      limit: {
        seam: "Event<{ key: str, value: f64 }>",
        note: "sets the limit of the dial named by key to value. A record naming a dial the panel lacks is ignored.",
      },
      reading: {
        each: "dial",
        seam: "f64",
        default: 0,
        note: "the latest number sent to the dial of this name; the dial shows it and compares it with its limit. 0 until a sender wires one in.",
      },
    },
  },
  state: {
    dials: list(struct({
      name: "str",
      min: "f64",
      max: "f64",
      limit: "f64",
      reading: opt("f64"),
      over: "bool",
    })),
  },
  text(state) {
    if (state.dials.length === 0) return "(no dials)";
    return state.dials
      .map((d) => {
        const reading = d.reading === null ? "--" : String(d.reading);
        return `${d.name}  ${reading}  limit ${d.limit}  [${d.min}..${d.max}]${d.over ? "  OVER" : ""}`;
      })
      .join("\n");
  },
});

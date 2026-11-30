import { defineDialect, opt, struct } from "kit/define";

// What a gauge Program means. A dial is a name with a range and a limit.
// Its latest reading and whether it is over the limit are run state.
export const gaugeDialect = defineDialect({
  name: "gauge",

  // The panel draws in its own units: 10 per dial across, 10 down.
  frames: {
    panel: {
      dims: 2,
      note: "panel units: dial i is centred at x = 10 * i + 5, y = 5; origin top left, y grows down; 10 units per dial",
      extent: (record) => ({
        min: [0, 0],
        max: [10 * Math.max(1, Object.keys(record.dial ?? {}).length), 10],
      }),
    },
  },

  ports: {
    out: {
      // One record each time a dial's reading moves over or back under its limit.
      passed: {
        each: "dial",
        seam: "Event<{ value: f64, over: bool }>",
        note: "one record when the named dial's reading goes over its limit (over: true) or back under it (over: false)",
      },
    },
    in: {
      // The latest number sent for each dial; keepLast 1 keeps only the newest.
      reading: {
        each: "dial",
        seam: "Event<{ value: f64 }>",
        delivery: { keepLast: 1 },
        note: "the latest reading for the named dial; a later one replaces it",
      },
      // Played by a person through the page's number Control, keyed by dial.
      setLimit: {
        seam: "Event<{ key: str, value: f64 }>",
        note: "sets the limit of the dial named by key",
      },
    },
  },

  // The dials are added by the Program: one struct field per declared dial.
  state: { dials: struct({}, { extensible: true }) },

  environment(program) {
    const state = {};
    for (const n of Object.keys(program.dial ?? {})) {
      state[n] = struct({
        min: "f64",
        max: "f64",
        limit: "f64",
        value: opt("f64"),
        over: "bool",
      });
    }
    return { state };
  },

  text(state) {
    const names = Object.keys(state.dials);
    if (names.length === 0) return "no dials";
    return names
      .map((n) => {
        const d = state.dials[n];
        const reading = d.value == null ? "no reading yet" : String(d.value);
        const over = d.over ? ", OVER" : "";
        return `${n}: ${reading} (range ${d.min} to ${d.max}, limit ${d.limit}${over})`;
      })
      .join("\n");
  },
});

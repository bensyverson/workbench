// The harness's own solution of the gauge task: it shows the check can pass a package. No leg is given it.
import { defineDialect, exact, list, struct } from "kit/define";

export const gaugeDialect = defineDialect({
  name: "gauge",
  numberType: "f64",
  text: (s) => s.dials.map((d) => `${d.name} ${d.value} of ${d.limit}`).join(", "),
  targets: { js: { accepts: "*", compare: exact() } },
  state: { dials: list(struct({ name: "str", value: "f64", limit: "f64", x: "f64" }), 8) },
  frames: { panel: { dims: 2, note: "pixels from the panel's top left corner", extent: () => ({ min: [0, 0], max: [400, 120] }) } },
  ports: {
    in: {
      reading: { each: "dial", seam: "Event<{ value: f64 }>", note: "a number for that dial to show" },
      limit: { seam: "Event<{ key: str, value: f64 }>", note: "a new limit for the dial the key names" },
    },
    out: { passed: { each: "dial", seam: "Event<{ value: f64 }>", note: "that dial passed its limit, with the number that did" } },
  },
});

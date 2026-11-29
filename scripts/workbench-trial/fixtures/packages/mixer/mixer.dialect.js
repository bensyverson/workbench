import { defineDialect, exact } from "kit/define";

// A three-channel mixer (a trial fixture): it sums its channels and scales the sum by its master level. Its meter is
// a small view in cells, so it can be placed on another part's view.
export const mixerDialect = defineDialect({
  name: "mixer",
  numberType: "f64",
  text: (s) => `mix ${s.mix} at level ${s.level}`,
  spaces: {},
  objects: { In: { label: "the inputs (inp)", members: {} } },
  globals: { inp: "In" },
  inputs: { object: "In", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  state: { level: "f64", mix: "f64" },
  frames: { cell: { dims: 2, note: "the meter, in cells", extent: () => ({ min: [0, 0], max: [3, 1] }) } },
  ports: {
    in: {
      a: { seam: "f64", default: 0, note: "the first channel" },
      b: { seam: "f64", default: 0, note: "the second channel" },
      c: { seam: "f64", default: 0, note: "the third channel" },
      level: { seam: "Event<{ value: f64 }>", note: "the master level, 0 to 2" },
    },
    out: { mix: { seam: "f64", from: "mix", note: "the three channels summed, times the master level" } },
  },
});

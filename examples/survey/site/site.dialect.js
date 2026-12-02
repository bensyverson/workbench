import { defineDialect, exact, list, struct, vector } from "kit/define";

// A survey site (a stacked-views example, not a founding one): samples lying on a rectangle of ground, measured in
// meters. The site declares any number of named probes, each standing wherever another package says; a sample within reach
// of a probe is taken, once, by the first probe declared that reaches it, and the site says so with one record. Its picture is a view (site.ui.js); nothing here draws.

export const siteDialect = defineDialect({
  name: "site",
  numberType: "f64",
  types: { vec2: vector(2, "f64") },
  text: (s) => [`${s.left} of ${s.samples.length} samples left on ${s.width} by ${s.height} m`, ...s.samples.map((x, i) => `sample ${i}: worth ${x.worth} at (${x.x}, ${x.y})${x.taken ? ", taken" : ""}`)].join("\n"),
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} }, In: { label: "the inputs (inp)", members: {} } },
  globals: { $: "Params", inp: "In" },
  inputs: { object: "In", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: {
    width: "f64",
    height: "f64",
    left: "f64",
    samples: list(struct({ x: "f64", y: "f64", worth: "f64", taken: "bool" }), 64),
  },
  frames: {
    m: {
      dims: 2,
      note: "meters on the ground: x east and y south of the site's north-west corner",
      extent: (record) => ({ min: [0, 0], max: [record.size.width, record.size.height] }),
    },
  },
  ports: {
    in: { probe: { each: "probes", seam: "point2@m", default: [-1000, -1000], note: "where the probe of that name stands; a sample within reach of one is taken, by the first probe declared that reaches it" } },
    out: {
      taken: { seam: "Event<{ at: point2@m, worth: f64 }>", note: "one record per sample taken: where it lay and what it is worth" },
      left: { seam: "f64", from: "left", note: "how many samples are not yet taken" },
    },
  },
});

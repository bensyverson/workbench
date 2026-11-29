import { defineDialect, list, exact } from "kit/define";

// The camera trial checker's reference camera (a fixture, never a leg's input): a scene of point lights and discs in
// front of a lens, and a film behind it. The lens is not in the Program: it arrives on the value input `lens`.

export const cameraDialect = defineDialect({
  name: "camera",
  numberType: "f64",
  text: (s) => `film ${s.cols} x ${s.rows}: ${s.reached} of ${s.sent} rays reached it through ${s.surfaces} surfaces`,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} }, Inputs: { label: "the value inputs", members: {} } },
  globals: { $: "Params", inp: "Inputs" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  inputs: { object: "Inputs", name: "inp" },
  environment() { return { objects: { Params: { members: {} } } }; },
  state: {
    cols: "f64", rows: "f64", sent: "f64", reached: "f64", surfaces: "f64", seen: "f64",
    // the brightest cell, which the film view scales its shades by: kept here so the view decides nothing
    peak: "f64",
    film: list("f64", 4096),
    // the same light split by color, for the film view: each cell's share that a wavelength's tint puts in each channel
    red: list("f64", 4096), green: list("f64", 4096), blue: list("f64", 4096),
  },
  frames: { mm: { dims: 1, note: "millimeters" } },
  ports: {
    in: {
      lens: { seam: "list<{ radius: f64@mm, thickness: f64@mm, index: f64, abbe: f64, semi: f64@mm, stop: bool }, 24>", required: true,
        note: "the lens to look through, one record per surface from the object side: radius (0 is flat, positive has its center on the film side), thickness to the next surface, the index after it at 587.6 nm and its Abbe number (0: no dispersion), the clear semi-diameter, and whether it is the stop" },
    },
    out: {
      film: { seam: "list<f64, 4096>", from: "film", note: "the light each film cell caught, row by row from the bottom left" },
    },
  },
});

import { defineDialect, exact, list } from "kit/define";

export const filmcamDialect = defineDialect({
  name: "filmcam",
  numberType: "f64",
  spaces: { none: { pure: true } },
  objects: { Inputs: { label: "the value inputs", members: {} } },
  globals: { inp: "Inputs" },
  inputs: { object: "Inputs", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  state: {
    film: list("f64", 6144),
    pixels: list("str", 6144),
    cols: "f64",
    rows: "f64",
    width: "f64",
    height: "f64",
    traced: "f64",
    landed: "f64",
    status: "str",
    key: "str",
  },
  frames: {
    mm: { dims: 1, note: "millimetres" },
  },
  ports: {
    in: {
      lens: {
        seam: "list<{ radius: f64@mm, thickness: f64@mm, index: f64, abbe: f64, semi: f64@mm, stop: bool }, 24>",
        default: [],
        note: "the lens to photograph through, one record per surface from the scene's side. radius: 0 is flat, positive has its center on the film side. thickness: along the axis to the next surface. index: refractive index after the surface at 587.6 nm. abbe: Abbe number of what follows, 0 for no dispersion. semi: radius of the clear opening (on the stop, the opening in use). Empty: the film stays dark",
      },
    },
    out: {
      film: {
        seam: "list<f64, 6144>",
        from: "film",
        note: "the light each film cell caught, all wavelengths together, row by row: value row * cols + col, column 0 at the left and row 0 at the bottom, seen from the scene toward the film; linear scale",
      },
    },
  },
  text(state) {
    return `${state.status}\nfilm ${state.width} x ${state.height} mm, ${state.cols} x ${state.rows} cells\n${state.traced} rays traced, ${state.landed} landed on the film`;
  },
});

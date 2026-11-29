import { defineDialect, exact, list } from "kit/define";

// The film's grid is cut into at most 64 by 64 cells; the state's lists hold up to 4096 of them.
const CELLS = 4096;

export const cameraDialect = defineDialect({
  name: "camera",
  numberType: "f64",
  spaces: { none: { pure: true } },
  objects: { In: { label: "the inputs (inp)", members: {} } },
  globals: { inp: "In" },
  inputs: { object: "In", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  frames: {
    // Lengths along the lens's axis, in millimetres (the same unit as the Lens package's mm; the glue relates them).
    mm: { dims: 1, note: "millimetres along the lens's axis, from the first surface toward the film" },
    // The film, in millimetres from the axis, with the scene's x and y (a light above the axis lands below it).
    film: {
      dims: 2,
      note: "the film, from the axis, in the scene's x and y: a light above the axis lands below it (the image is turned over)",
      extent: (record) => ({
        min: [-record.film.width / 2, -record.film.height / 2],
        max: [record.film.width / 2, record.film.height / 2],
      }),
    },
  },
  ports: {
    in: {
      lens: {
        seam: "list<{ radius: f64@mm, thickness: f64@mm, index: f64, abbe: f64, semi: f64@mm, stop: bool }, 24>",
        required: true,
        note: "the lens in front of the film, one record per surface from the scene's side, as the Lens package's lens output gives it. The camera traces through every surface it lists; it holds no lens of its own",
      },
    },
    out: {
      film: {
        seam: `list<f64, ${CELLS}>`,
        from: "light",
        note: "the light each cell caught, all wavelengths together: cols x rows values, row by row from the bottom (value row * cols + col). A number is the light's amount on a linear scale; 0 is dark",
      },
    },
  },
  state: {
    cols: "f64",
    rows: "f64",
    width: "f64",
    height: "f64",
    light: list("f64", CELLS),
    red: list("f64", CELLS),
    green: list("f64", CELLS),
    blue: list("f64", CELLS),
    total: "f64",
    landed: "f64",
    lens: "str",
    sources: "f64",
    status: "str",
  },
  text(state) {
    return [`camera: ${state.cols} x ${state.rows} cells`, `sources: ${state.sources}`, state.status].join("\n");
  },
});

import { defineDialect, exact, list, struct } from "kit/define";

// A rover (a stacked-views example, not a founding one): it drives over a field measured in meters, steered by four
// buttons, and says where it is. It knows nothing of what lies on the field: another package reads its position over
// a wire. Its picture is a view (rover.ui.js); nothing here draws.

export const roverDialect = defineDialect({
  name: "rover",
  numberType: "f64",
  text: (s) => `at (${s.x.toFixed(1)}, ${s.y.toFixed(1)}) heading ${s.heading}, ${s.driven.toFixed(1)} m driven`,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: {
    x: "f64",
    y: "f64",
    // degrees clockwise from north, the way it last drove
    heading: "f64",
    driven: "f64",
    width: "f64",
    height: "f64",
    // the buttons as the last record gave them: held until the next one
    drive: struct({ up: "bool", down: "bool", left: "bool", right: "bool" }),
    // where it has been, oldest first, a point every few meters
    trail: list(struct({ x: "f64", y: "f64" }), 48),
  },
  frames: {
    d: {
      dims: 2,
      note: "meters on the rover's field: x east and y south of the field's north-west corner",
      extent: (record) => ({ min: [0, 0], max: [record.field.width, record.field.height] }),
    },
  },
  ports: {
    in: { drive: { seam: "Event<{ up: bool, down: bool, left: bool, right: bool }>", note: "the four drive buttons, each true while held" } },
    out: { at: { seam: "point2@d", from: (s) => [s.x, s.y], note: "where the rover stands" } },
  },
});

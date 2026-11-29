import { defineDialect, exact, list, struct } from "kit/define";

const W = 1000, H = 560;
const line = struct({ points: list(list("f64", 2), 64), color: "str", width: "f64" });

export const lensbenchDialect = defineDialect({
  name: "lensbench",
  numberType: "f64",
  spaces: { none: { pure: true } },
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const members = {};
    for (const n of Object.keys(program.params ?? {})) members[n] = "f64";
    return { objects: { Params: { members } } };
  },
  state: {
    efl: "f64",
    bfl: "f64",
    fnumber: "f64",
    field: "f64",
    imageHeight: "f64",
    formatHalfAngle: "f64",
    status: "str",
    label: "str",
    glass: list(struct({ points: list(list("f64", 2), 64) }), 24),
    lines: list(line, 80),
    grips: list(struct({ x: "f64", y: "f64", ax: "f64", to: "str" }), 24),
    surfaces: list(struct({ radius: "f64", thickness: "f64", glass: "str", semi: "f64" }), 24),
    // What the lens port offers: each surface as numbers alone, so a consumer needs no glass table.
    prescription: list(struct({ radius: "f64", thickness: "f64", index: "f64", semi: "f64", stop: "bool" }), 24),
  },
  colors: {
    paper: "#10141c", glass: "#7fb8ff40", edge: "#a8ceff", ink: "#dfe6f2",
  },
  frames: {
    view: { dims: 2, note: "the cross-section drawing, origin top left, y down; the object side is left",
      extent: () => ({ min: [0, 0], max: [1000, 560] }) },
    mm: { dims: 1, note: "millimetres of lens length" },
  },
  ports: {
    out: {
      efl: { seam: "f64@mm", from: "efl", note: "paraxial effective focal length at the d line; 0 when the lens does not focus" },
      bfl: { seam: "f64@mm", from: "bfl", note: "distance from the last surface to the paraxial focus; 0 when the lens does not focus" },
      lens: {
        seam: "list<{ radius: f64@mm, thickness: f64@mm, index: f64, semi: f64@mm, stop: bool }, 24>",
        from: "prescription",
        note: "the lens as data, one record per surface from the object side. radius: 0 is flat, positive has its center on the image side. thickness: the distance along the axis to the next surface (0 on the last). index: the refractive index (d line) of what follows the surface, 1 for air. semi: the radius of the surface's clear opening; on the stop it is the opening the f-number in use leaves. stop: true on the aperture stop",
      },
      view: {
        seam: "Draw<200>@view",
        note: "the cross-section: elements, stop, image plane and traced rays",
        layers: [
          { from: () => [{ op: "rect", at: [0, 0], size: [1000, 560], fill: "paper" }] },
          { each: "glass", from: (g) => ({ op: "line", points: g.points, width: 1.5, stroke: "edge", closed: true, fill: "glass" }) },
          { each: "lines", from: (l) => ({ op: "line", points: l.points, width: l.width, stroke: l.color }) },
          { from: (s) => [{ op: "text", at: [12, 12], str: s.label, font: "mono", fill: "ink" },
                          { op: "text", at: [12, 536], str: s.status, font: "mono", fill: "ink" }] },
        ],
      },
    },
  },
  text(state) {
    const rows = state.surfaces.map((s, i) =>
      `${i + 1}: R ${s.radius === 0 ? "flat" : s.radius}  t ${s.thickness}  ${s.glass}  semi ${s.semi}`);
    return [state.label, state.status, ...rows].join("\n");
  },
});

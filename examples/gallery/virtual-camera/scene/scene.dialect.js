import { defineDialect, struct, list, opt, vector, enumOf } from "kit/define";
import { textPicture } from "./optics.js";

const kind = enumOf(["ball", "card", "cone", "lamp"]);
const lensData = struct({ focal: "f64", aperture: "f64", focus: "f64", sensor: "f64" });

export const sceneDialect = defineDialect({
  name: "scene",
  types: { v2: vector(2, "f64") },
  frames: {
    mm: { dims: 1, note: "millimeters: focal length and sensor width" },
    depth: { dims: 1, note: "meters in front of the camera, along the lens axis" },
    map: { dims: 2, note: "top view in meters: x right of the lens axis, y is 8 minus the depth, so the camera is at the bottom", extent: () => ({ min: [-3, 0], max: [3, 8] }) },
    image: { dims: 2, note: "cells of the picture, from its top left", extent: () => ({ min: [0, 0], max: [64, 48] }) },
  },
  objects: { In: { label: "the inputs (inp)", members: {} } },
  globals: { inp: "In" },
  inputs: { object: "In", name: "inp" },
  state: {
    shapes: list(struct({ id: "str", kind, x: "f64", y: "f64", z: "f64", size: "f64", color: "str" }), 12),
    eye: "f64",
    backdrop: "f64",
    lens: lensData,
    selected: "str",
    drag: opt(struct({ id: "str", x: "f64", z: "f64" })),
    mark: opt(struct({ x: "f64", y: "f64" })),
    rows: list("str", 48),
    near: "f64",
    far: "f64",
    across: "f64",
    info: list(struct({ id: "str", blur: "f64" }), 12),
  },
  ports: {
    out: {
      focusRequest: { seam: "Event<{ distance: f64@depth }>", note: "a person asked to focus at this distance (a tap or a button)" },
    },
    in: {
      lens: {
        seam: "{ focal: f64@mm, aperture: f64, focus: f64@depth, sensor: f64@mm }",
        default: { focal: 70, aperture: 1.4, focus: 1.5, sensor: 36 },
        note: "the lens that looks at this scene",
      },
      move: { seam: "Event<{ id: str, to: point2@map = [0, 0], phase: 'preview' | 'commit' | 'cancel' | 'outside' = 'commit' }>", note: "drag a shape on the top view" },
      select: { seam: "Event<{ id: str }>", note: "choose the shape to edit" },
      edit: { seam: "Event<{ id: str, prop: 'x' | 'y' | 'z' | 'size', value: f64 }>", note: "set one number of a shape" },
      ask: { seam: "Event<{ id: str }>", note: "focus on this shape" },
      tap: { seam: "Event<{ x: f64, y: f64 }>", note: "focus on what is at this picture cell" },
      reset: { seam: "Event<{ go: bool = true }>", note: "put every shape back where the Program has it" },
    },
  },
  text: (s) => textPicture(s),
});

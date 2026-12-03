import { defineDialect, struct, list } from "kit/define";

const optics = { focal: "f64", aperture: "f64", focus: "f64", sensor: "f64" };

export const lensDialect = defineDialect({
  name: "lens",
  frames: {
    mm: { dims: 1, note: "millimeters: focal length and sensor width" },
    dist: { dims: 1, note: "meters in front of the camera, along the lens axis" },
  },
  state: {
    data: struct(optics),
    focalPos: "f64",
    focusPos: "f64",
    preset: "str",
    presets: list(struct({ id: "str", focal: "f64", aperture: "f64", focus: "f64", sensor: "f64" }), 8),
    held: struct({ nearer: "bool", farther: "bool", wider: "bool", narrower: "bool", zoomIn: "bool", zoomOut: "bool" }),
    angle: "f64",
    pupil: "f64",
    hyperfocal: "f64",
  },
  ports: {
    out: {
      lens: { seam: "{ focal: f64@mm, aperture: f64, focus: f64@dist, sensor: f64@mm }", from: "data", note: "the lens as it is set: focal length, f-number, focus distance, sensor width" },
    },
    in: {
      focusOn: { seam: "Event<{ distance: f64@dist }>", note: "focus at this distance (autofocus)" },
      adjust: { seam: "Event<{ what: 'focal' | 'focalPos' | 'focusPos' | 'focus' | 'aperture' | 'sensor', value: f64 }>", note: "set one lens setting; the Pos forms are 0 to 1 on a log scale" },
      choose: { seam: "Event<{ preset: str }>", note: "take a declared preset by name" },
      nudge: { seam: "Event<{ nearer: bool, farther: bool, wider: bool, narrower: bool, zoomIn: bool, zoomOut: bool }>", note: "keys held: rack focus, step the aperture, zoom" },
    },
  },
  text: (s) => `lens ${s.data.focal.toFixed(0)}mm f/${s.data.aperture.toFixed(1)} focus ${s.data.focus.toFixed(2)}m sensor ${s.data.sensor.toFixed(1)}mm\nangle of view ${s.angle.toFixed(1)} deg, opening ${s.pupil.toFixed(1)}mm, preset ${s.preset || "-"}`,
});

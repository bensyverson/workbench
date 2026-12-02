import { defineUI, split, tabs } from "kit/define";
import { lens } from "./lensbench.grammar.js";

export const lensUI = defineUI(lens, {
  views: {
    section: { render: "./section.view.js", label: "Cross-section", frame: "section" },
    prescription: { render: "./prescription.view.js", label: "Prescription" },
    spot: { render: "./spot.view.js", label: "Spots" },
    fan: { render: "./fan.view.js", label: "Ray fans" },
    mtf: { render: "./mtf.view.js", label: "MTF" },
    aberr: { render: "./aberr.view.js", label: "Aberrations" },
  },
  layout: split("row", [5, 2], split("column", [5, 4], "section", tabs("prescription", "spot", "fan", "mtf", "aberr")), "controls"),
  controls: {
    fnumber: { kind: "number", label: "f-number", min: 0.7, max: 22, value: 2.8, curve: "log", step: 0.1, to: "param.fnumber", note: "the working f-number: the stop opens or closes to match, up to what the lens allows" },
    objdist: { kind: "number", label: "object distance (mm; top = infinity)", min: 150, max: 1000000, value: 1000000, curve: "log", step: 10, to: "param.objdist" },
    sensor: { kind: "number", label: "custom sensor diagonal (mm)", min: 5, max: 120, value: 43.27, curve: "log", step: 0.01, to: "param.sensor", note: "the frame is drawn 3:2; the field points are fractions of the half-diagonal" },
    format: { kind: "choice", label: "sensor format", options: ["custom", "full-frame", "aps-c", "micro-4-3", "1-inch", "medium"], value: "custom", note: "a standard format sets the diagonal; custom uses the diagonal below" },
    row: { kind: "number", label: "surface the table edits", min: 1, max: 20, value: 1, step: 1, note: "click a row of the Prescription table to choose it" },
    wave: { kind: "choice", label: "wavelengths", options: ["d", "FdC"], value: "d", look: "tabs", note: "d alone, or F, d and C (blue, green, red) to show chromatic aberration" },
    focus: { kind: "number", label: "image plane shift (mm)", min: -5, max: 5, value: 0, step: 0.01, note: "from the paraxial focus; negative moves the plane toward the lens" },
    autofocus: { kind: "buttons", label: "focus", buttons: ["best"], note: "moves the image plane to where the spots over the field are smallest" },
    field: { kind: "choice", label: "ray fan field point", options: ["axis", "mid", "edge"], value: "axis", look: "tabs" },
    rays: { kind: "number", label: "rays per fan in the section", min: 3, max: 11, value: 7, step: 2 },
    mtfmax: { kind: "number", label: "MTF range (lp/mm)", min: 20, max: 400, value: 100, curve: "log", step: 5 },
    wspot: { kind: "number", label: "optimizer: small spots", min: 0, max: 10, value: 5, step: 0.5, note: "priority weights for the Optimize action (it moves radii only): higher counts for more" },
    wfocal: { kind: "number", label: "optimizer: hold focal length", min: 0, max: 10, value: 3, step: 0.5, note: "above 0 the radii scale together to keep the focal length; 0 lets it drift" },
    wtrack: { kind: "number", label: "optimizer: short lens (to the image)", min: 0, max: 10, value: 1, step: 0.5 },
  },
  grips: {
    radius: { each: "surfaces", kind: "length", label: "radius", step: 0.1, at: (s) => [s.hx, s.hy], axis: (s) => [s.slope, 0], to: (s) => s.tr },
    size: { each: "surfaces", kind: "length", label: "semi-diameter", step: 0.1, at: (s) => [s.sx, s.sy], axis: () => [0, -1], to: (s) => s.ts },
    gap: { each: "gaps", kind: "length", label: "thickness", step: 0.05, at: (g) => [g.x, 0], axis: () => [1, 0], to: (g) => g.tt },
  },
  actions: {
    optimize: { label: "Optimize radii", module: "./actions.js", export: "optimize", gives: "edits" },
    csv: { label: "Export prescription (.csv)", module: "./actions.js", export: "exportCsv", gives: "file" },
    zmx: { label: "Export Zemax-style (.zmx)", module: "./actions.js", export: "exportZmx", gives: "file" },
  },
});

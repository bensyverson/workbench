import { defineDialect, exact, list, struct } from "kit/define";

// The Lens Bench's language. A Program declares a lens as surfaces in order from the object side:
// each surface has a radius (absent for a flat one), the thickness to the next surface (absent for the
// last), the glass after it (a six-digit code from glasses.json, or "air") and a semi-diameter.
// The run's state is the traced lens: the paraxial EFL and BFL, the outline of every surface, the
// Grip targets of the curved ones and the legs of the traced rays. The runtime computes it.

export const lensbenchDialect = defineDialect({
  name: "lensbench",
  numberType: "f64",
  spaces: { lens: { pure: true } },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},

  files: {
    glasses: {
      kind: "json",
      path: "glasses.json",
      note: "the optical glasses by six-digit code: nd (index at the d line) and vd (Abbe number), with the patent each comes from",
    },
  },

  // The cross-section's frame, in millimetres: x along the axis (object side at the left), y across it.
  // A fixed extent, so the picture does not move while a person drags.
  frames: {
    section: {
      dims: 2,
      note: "millimetres: x along the optical axis, from the object side (left) to the image side; y across it, 0 on the axis",
      extent: () => ({ min: [-20, -60], max: [240, 60] }),
    },
  },

  ports: {
    out: {
      efl: { seam: "f64", from: "efl", note: "the effective focal length in millimetres, paraxial, for the d line (object at infinity)" },
      bfl: { seam: "f64", from: "bfl", note: "the back focal length in millimetres: from the last surface to the paraxial focus" },
    },
  },

  state: {
    efl: "f64",
    bfl: "f64",
    problem: "str",
    imageX: "f64",
    imageHalf: "f64",
    curves: list(struct({ name: "str", target: "str", cx: "f64", cy: "f64", rx: "f64", ry: "f64" }), 16),
    outline: list(struct({ s: "f64", x: "f64", y: "f64", solid: "f64" }), 320),
    segs: list(struct({ x0: "f64", y0: "f64", x1: "f64", y1: "f64", lost: "f64" }), 420),
  },

  text(state) {
    if (state.problem !== "") return `lens: cannot trace: ${state.problem}`;
    return `lens: EFL ${state.efl.toFixed(2)} mm, BFL ${state.bfl.toFixed(2)} mm, ${state.segs.length} ray legs`;
  },
});

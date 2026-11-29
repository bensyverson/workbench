// The lens bench with two Draw outputs and a pointer input, for the cases that are about the older picture path (a
// Draw stage, its pointer, a Draw output's tile). It is a test helper, not a fixture: the fixtures declare no Draw, so
// a test that needs a Draw port builds it here, and this file goes with the cut that deletes Draw.
import { defineDialect, defineGrammar, pointerSeam, name, data } from "../index.js";
import { lensDecl } from "../fixtures/controls-dialects.js";

const DRAW_LIST = { seam: "Draw<16>@px", note: "a list", from: () => [{ op: "rect", at: [0, 0], size: [1, 1], fill: "#ffffff" }] };

/** A pointer seam missing fields. */
export const THIN = "Event<{ phase: 'down' | 'move' | 'up' | 'cancel' | 'wheel' | 'leave', at: point2@px }>";

/** The lens Dialect's declaration with `view` and `chart` Draw outputs and the `pointer` and `thin` inputs. */
export const drawLensDecl = () => {
  const decl = lensDecl();
  const ports = { in: { ...decl.ports.in, pointer: { seam: pointerSeam("px"), note: "the pointer" }, thin: { seam: THIN, note: "a thin seam" } }, out: { ...decl.ports.out, view: DRAW_LIST, chart: DRAW_LIST } };
  return { ...decl, ports };
};

/** The lens Grammar over that Dialect. */
export const drawLens = () => defineGrammar(defineDialect(/** @type {any} */ (drawLensDecl())), {
  root: "bench", params: { slot: "param" },
  constructs: { bench: { opens: [name()], slots: {
    param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
    surface: { kind: "decl", args: [data({ radius: data("number", { min: -500, max: 500 }), gap: data("number", { min: 0, max: 50 }) })] },
  } } },
});

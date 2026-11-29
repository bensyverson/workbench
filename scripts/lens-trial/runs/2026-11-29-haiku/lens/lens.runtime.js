import { defineRuntime } from "kit/define";
import { lens } from "./lens.grammar.js";
import { traceLens } from "./lens.trace.js";

// The run. The lens is traced when it starts, and again when a person moves the
// aperture or the field angle; otherwise the state stays as it was. The clock
// is demand-driven: nothing moves on a timer.
export const lensRuntime = defineRuntime(lens, {
  clock: () => ({ demand: true }),
  init: (record, ctx) =>
    traceLens(record, ctx.files.glasses, ctx.params.fNumber, ctx.params.fieldAngle, ctx.params.imageHeight, ctx.params.fNumber),
  step(state, ctx) {
    let fN = state.fNumber;
    let fA = state.fieldAngle;
    const ap = ctx.inputs.aperture;
    const fd = ctx.inputs.field;
    if (ap.length > 0) fN = ap[ap.length - 1].value;
    if (fd.length > 0) fA = fd[fd.length - 1].value;
    if (fN === state.fNumber && fA === state.fieldAngle) return state;
    return traceLens(ctx.record, ctx.files.glasses, fN, fA, state.imageHeight, state.designF);
  },
  events: { in: { aperture: 16, field: 16 }, out: {} },
});
